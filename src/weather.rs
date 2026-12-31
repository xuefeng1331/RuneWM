//! The weather, for the widget. A small program of its own asks open-meteo.com, so nothing waits for a slow network.

use std::{io::Write, process::Command, time::Duration};

use crate::{state::Rune, widgets::Which};

/// The weather of now, and what the next days bring.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Weather {
    pub place: String,
    pub code: u32,
    pub temp: f32,
    pub feels: f32,
    pub wet: f32,
    pub wind: f32,
    pub day: bool,
    /// Mon, its code, the highest and the lowest temperature; the first one is today
    pub days: Vec<(&'static str, u32, f32, f32)>,
}

/// What the numbers of the weather service mean, in a word or two.
pub fn word(code: u32) -> &'static str {
    match code {
        0 => "clear", 1 => "mostly clear", 2 => "some clouds", 3 => "cloudy", 45 | 48 => "fog", 51..=57 => "drizzle", 61..=67 => "rain",
        71..=77 => "snow", 80..=82 => "showers", 85 | 86 => "snow showers", 95..=99 => "thunder", _ => "who knows",
    }
}

const SUN: [&str; 5] = [r"   \  |  /   ", r"    .---.    ", r" -- (   ) -- ", r"    `---'    ", r"   /  |  \   "];
const MOON: [&str; 5] = [r"     .--.    ", r"   .' .'   * ", r"   | (       ", r"   `. `.  *  ", r"     `--'    "];
const PARTLY: [&str; 5] = [r"  \  /       ", r"   .-..--.   ", r" -( .(    ). ", r"   (___.__)_)", r"  /          "];
const FOG: [&str; 5] = [r"             ", r" _ - _ - _ - ", r"  _ - _ - _  ", r" _ - _ - _ - ", r"             "];
const CLOUD: [&str; 3] = [r"     .--.    ", r"  .-(    ).  ", r" (___.__)__) "];

/// A small picture, and for every letter whether it is the sun or the moon, a cloud, or what falls out of it.
pub fn drawing(code: u32, day: bool) -> Vec<Vec<(char, Kind)>> {
    let falls = match code {
        0 | 1 => return plain(if day { &SUN } else { &MOON }, |_, _| Kind::Light),
        // the cloud covers the sun from its first dot on
        2 => return plain(&PARTLY, |x, y| if y == 0 || y == 4 || x < 4 || y == 1 && x < 6 { Kind::Light } else { Kind::Cloud }),
        45 | 48 => return plain(&FOG, |_, _| Kind::Cloud),
        51..=57 => [r"   '  '  '   ", r"  '  '  '    "],
        61..=67 => [r"   / / / /   ", r"  / / / /    "],
        71..=77 | 85 | 86 => [r"   *  *  *   ", r"  *  *  *    "],
        80..=82 => [r"   / /  / /  ", r"     / /     "],
        95..=99 => [r"   / _/ / /  ", r"  / /_ / /   "],
        _ => ["             "; 2],
    };
    let mut out = plain(&CLOUD, |_, _| Kind::Cloud);
    out.extend(plain(&falls, |x, y| if code >= 95 && (y == 0 && (5..7).contains(&x) || y == 1 && (4..6).contains(&x)) { Kind::Light } else { Kind::Drop }));
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind { Light, Cloud, Drop }

fn plain(rows: &[&str], kind: impl Fn(usize, usize) -> Kind) -> Vec<Vec<(char, Kind)>> {
    rows.iter().enumerate().map(|(y, row)| row.chars().enumerate().map(|(x, c)| (c, kind(x, y))).collect()).collect()
}

/// Why there is no weather.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// it may be there in a moment
    Answer(String),
    /// waiting doesn't help
    Place(String),
}

/// Reads what the program below prints.
pub fn read(text: &str) -> Result<Weather, No> {
    match text.split_at_checked(1) {
        Some(("!", why)) => return Err(No::Answer(why.into())),
        Some(("?", why)) => return Err(No::Place(why.into())),
        _ => {}
    }
    let mut lines = text.lines();
    let bad = || No::Answer("The answer makes no sense".into());
    let head: Vec<&str> = lines.next().unwrap_or("").split('\t').collect();
    let [place, numbers @ ..] = head.as_slice() else { return Err(bad()) };
    let numbers: Vec<f32> = numbers.iter().filter_map(|n| n.parse().ok()).collect();
    let [temp, feels, wet, code, wind, day] = numbers[..] else { return Err(bad()) };
    let days = lines.filter_map(|l| {
        let mut words = l.split(',');
        let day = weekday(words.next()?)?;
        let mut number = || words.next()?.parse::<f32>().ok();
        Some((day, number()? as u32, number()?, number()?))
    }).collect();
    Ok(Weather { place: place.to_string(), code: code as u32, temp, feels, wet, wind, day: day > 0.0, days })
}

/// The day of a date such as 2027-01-01.
fn weekday(date: &str) -> Option<&'static str> {
    let mut parts = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    // years begin in March here, so the odd day comes last
    let (y, m) = if m < 3 { (y - 1, m + 12) } else { (y, m) };
    let day = d + (13 * (m + 1)) / 5 + y + y / 4 - y / 100 + y / 400;
    (1..=14).contains(&m).then(|| ["Sat", "Sun", "Mon", "Tue", "Wed", "Thu", "Fri"][day.rem_euclid(7) as usize])
}

fn get(address: &str) -> Result<String, No> {
    let out = Command::new("curl").args(["-fsS", "--proto", "=https", "-m", "20", "--max-filesize", "200000", address]).output()
        .map_err(|_| No::Answer("The program curl is missing".into()))?;
    // what curl has to say is for people who know what a resolver is
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into()) } else { Err(No::Answer("No answer from open-meteo.com. It is asked again soon.".into())) }
}

/// As a part of an address.
fn escaped(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// What stands behind this name in the first answer. Enough for numbers and names.
fn after<'a>(json: &'a str, name: &str) -> Option<&'a str> {
    let rest = json.split_once(&format!("\"{name}\":"))?.1;
    match rest.strip_prefix('"') {
        Some(text) => text.split('"').next(),
        None => rest.split([',', '}']).next(),
    }
}

/// Two numbers, such as 21.03,105.85.
fn spot(place: &str) -> Option<(f64, f64)> {
    let (north, east) = place.split_once(',')?;
    let (north, east) = (north.trim().parse().ok()?, east.trim().parse().ok()?);
    ((-90.0..=90.0).contains(&north) && (-180.0..=180.0).contains(&east)).then_some((north, east))
}

fn ask(place: &str, fahrenheit: bool) -> Result<String, No> {
    let (name, (north, east)) = match spot(place) {
        Some(at) => (String::from("Weather"), at),
        None => {
            let found = get(&format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=1&language=en&format=json", escaped(place)))?;
            let number = |name| after(&found, name)?.parse::<f64>().ok();
            let (Some(north), Some(east)) = (number("latitude"), number("longitude")) else { return Err(No::Place(format!("Nothing found for {place}. The nearest bigger city may help."))) };
            // a name with odd letters in it is better taken from the settings
            (after(&found, "name").filter(|n| !n.contains('\\')).unwrap_or(place).to_string(), (north, east))
        }
    };
    let units = if fahrenheit { "&temperature_unit=fahrenheit&wind_speed_unit=mph" } else { "" };
    let text = get(&format!("https://api.open-meteo.com/v1/forecast?latitude={north}&longitude={east}\
        &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m,is_day\
        &daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=7&timezone=auto&format=csv{units}"))?;
    said(&name, &text).ok_or(No::Answer("The answer makes no sense".into()))
}

/// The lines for the widget, from what the service sent: tables with their names on top, and empty lines between them.
fn said(name: &str, csv: &str) -> Option<String> {
    let mut tables = csv.split("\n\n").filter(|t| t.trim_start().starts_with("time,"));
    let (now, days) = (tables.next()?, tables.next()?);
    let now = now.trim().lines().nth(1)?.split_once(',')?.1.replace(',', "\t");
    let clean: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
    Some(format!("{clean}\t{now}\n{}", days.trim().lines().skip(1).collect::<Vec<_>>().join("\n")))
}

/// `runewm --weather PLACE celsius`: says it once, or why not, and then tries again until it works.
pub fn helper(place: &str, units: &str) -> i32 {
    // the form feed is the end of a page
    let say = |text: &str| { let mut out = std::io::stdout(); write!(out, "{text}\x0c").and_then(|()| out.flush()).is_ok() };
    let (file, whose) = (crate::launch::cache("weather"), format!("{place}\t{units}\n"));
    let age = || std::fs::metadata(&file).and_then(|m| m.modified()).ok()?.elapsed().ok();
    let old = std::fs::read_to_string(&file).ok().and_then(|t| t.strip_prefix(&whose).map(String::from));
    let good = |hours: f32| old.is_some() && age().is_some_and(|a| a.as_secs_f32() < hours * 3600.0);
    if good(OLD) && (!say(old.as_deref().unwrap_or("")) || good(0.4)) {
        return 0;
    }
    let mut wait = 15;
    loop {
        match ask(place, units == "fahrenheit") {
            Ok(text) => {
                // without it, it is only asked more often
                let _ = file.parent().map(std::fs::create_dir_all);
                let _ = std::fs::write(&file, whose + &text);
                say(&text);
                return 0;
            }
            Err(No::Place(why)) => {
                say(&format!("?{why}"));
                return 0;
            }
            // what was true an hour ago is better than nothing
            Err(No::Answer(why)) => if !good(OLD) && !say(&format!("!{why}")) { return 0 },
        }
        std::thread::sleep(Duration::from_secs(wait));
        wait = (wait * 2).min(600);
    }
}

/// Hours; what is older isn't the weather anymore.
const OLD: f32 = 6.0;

impl Rune {
    /// Asks for the weather twice an hour, but only if somebody wants to see it.
    pub fn start_weather(&mut self) {
        let set = &self.config.widgets;
        let on = crate::widgets::is_on(set, Which::Weather) && !set.weather_place.is_empty();
        self.weather.clear();
        if let (true, Ok(me)) = (on, std::env::current_exe()) {
            let units = crate::config::Field::text(&set.weather_units);
            let command = format!("exec {} --weather {} {units}", crate::desk::word(&me), crate::desk::word(set.weather_place.as_ref()));
            self.weather = vec![self.start_module("weather", 1800, &command, true, |state| &mut state.weather, 0)];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "latitude,longitude,elevation\n40.7,-74.0,7.0\n\ntime,temperature_2m (°C),apparent_temperature (°C),relative_humidity_2m (%),weather_code (wmo code),wind_speed_10m (km/h),is_day ()\n\
        2026-12-31T12:45,6.2,-2.2,64,3,12.9,1\n\ntime,weather_code (wmo code),temperature_2m_max (°C),temperature_2m_min (°C)\n2026-12-31,3,6.8,-0.8\n2027-01-01,71,6.0,-0.3\n";

    #[test]
    fn from_the_service_to_the_widget() {
        let is = read(&said("New York", CSV).unwrap()).unwrap();
        assert_eq!((is.place.as_str(), is.code, is.temp, is.feels, is.wet, is.wind, is.day), ("New York", 3, 6.2, -2.2, 64.0, 12.9, true));
        assert_eq!(is.days, [("Thu", 3, 6.8, -0.8), ("Fri", 71, 6.0, -0.3)]);
        assert_eq!((read("!No answer"), read("?Where")), (Err(No::Answer("No answer".into())), Err(No::Place("Where".into()))));
        for bad in ["", "Here", "Here\t1\t2", "<html>\n</html>"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        for bad in ["", "time,a\n1", "time,\n\ntime,\n", "<html>"] {
            assert_eq!(said("x", bad), None, "{bad}");
        }
    }

    #[test]
    fn places() {
        assert_eq!((spot("21.03, 105.85"), spot("Hanoi"), spot("99,1"), spot("Paris, Texas")), (Some((21.03, 105.85)), None, None, None));
        assert_eq!(escaped("Hà Nội&x=1"), "H%C3%A0%20N%E1%BB%99i%26x%3D1");
        let json = r#"{"results":[{"id":5,"name":"New York","latitude":40.7,"longitude":-74.0}]}"#;
        assert_eq!((after(json, "name"), after(json, "latitude"), after(json, "longitude"), after("{}", "name")), (Some("New York"), Some("40.7"), Some("-74.0"), None));
    }

    #[test]
    fn days_and_drawings() {
        assert_eq!(["2027-01-01", "2024-02-29", "2000-03-01", "nonsense"].map(weekday), [Some("Fri"), Some("Thu"), Some("Wed"), None]);
        for code in 0..100 {
            for day in [true, false] {
                let art = drawing(code, day);
                assert!(art.len() == 5 && art.iter().all(|r| r.len() == 13), "{code}");
            }
        }
    }
}
