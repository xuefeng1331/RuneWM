//! A program needs more rights than it has, and polkit wants a password for that. We are the ones who ask for it, in a window like the lock screen's.
//! The password goes to polkit's own helper and to nobody else; we never hear more than yes or no.

use std::{
    collections::{HashMap, VecDeque},
    future::poll_fn,
    io::{Read, Write},
    os::unix::net::UnixStream,
    pin::Pin,
    process::{Command, Stdio},
    time::Duration,
};

use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::channel::{self, Sender},
};
use tracing::{info, warn};
use zbus::{Connection, MessageStream, OwnedVariant, connection::Builder, export::futures_core::Stream, message::{Header, Type}};

use crate::{
    bus::call,
    config::{Effect, Place, named},
    gate::{Door, Gate, Person, Why, Word, real_name},
    motion::Run,
    render::{Elem, Pen, solid},
    session::Session,
    share::Answer,
    state::Rune,
};

named!(/// Who asks for the password of an administrator.
    Asker { Own = "own", Other = "other" });

/// The settings that begin with `ask_`.
#[derive(Clone, PartialEq, Debug)]
pub struct AskLook {
    pub by: Asker,
    pub place: Place,
    /// percent
    pub dim: i32,
    pub title: String,
    /// a rune, a word, or nothing
    pub sign: String,
    /// or as menus do
    pub open: Option<Effect>,
    pub close: Option<Effect>,
}

impl Default for AskLook {
    fn default() -> Self {
        Self { by: Asker::Own, place: Place::At(50.0, 45.0), dim: 45, title: String::new(), sign: "ᛉ".into(), open: None, close: None }
    }
}

const NAME: &str = "org.freedesktop.PolicyKit1";
const AUTHORITY: (&str, &str) = ("/org/freedesktop/PolicyKit1/Authority", "org.freedesktop.PolicyKit1.Authority");
const PATH: &str = "/org/runewm/PolicyKit1/AuthenticationAgent";
const SOCKET: &str = "/run/polkit/agent-helper.socket";
/// Where the helper is on systems that don't have the socket.
const HELPERS: &[&str] = &["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1", "/usr/lib/policykit-1/polkit-agent-helper-1"];

/// What somebody wants, and who may say yes to it.
pub struct Question {
    cookie: String,
    pub message: String,
    /// the program that wants it, or what will be run
    pub who: String,
    /// names of accounts
    people: Vec<String>,
    answer: Answer<()>,
}

enum News {
    Ready(Connection),
    Ask(Question),
    Cancel(String),
    /// polkit doesn't know us anymore, or never did
    Over(Option<zbus::Error>),
}

#[derive(Default)]
pub struct Asks {
    waiting: VecDeque<Question>,
    /// what the window is about
    now: Option<Question>,
    pub gate: Option<Gate>,
    /// and the one on its way out
    gone: Option<(Gate, Run)>,
    bus: Option<Connection>,
    started: bool,
    /// another program was started to ask
    other: bool,
    shade: Shade,
}

struct Shade(smithay::backend::renderer::element::Id);

impl Default for Shade {
    fn default() -> Self {
        Self(smithay::backend::renderer::element::Id::new())
    }
}

// ---- what polkit sees

#[derive(zbus::DBusError, Debug)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Refusal {
    #[zbus(error)]
    Bus(zbus::Error),
    Cancelled(String),
    Failed(String),
}

struct Agent {
    out: Sender<News>,
}

/// One line, however it came: nobody gets to draw the window themselves with a message that is full of new lines.
fn plain(text: &str, most: usize) -> String {
    let words: Vec<&str> = text.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty()).collect();
    let text = words.join(" ");
    if text.chars().count() <= most { text } else { text.chars().take(most - 1).chain(['…']).collect() }
}

/// What will be run, or the program that asked.
fn who_wants(details: &HashMap<String, String>) -> String {
    let get = |key: &str| details.get(key).filter(|v| !v.trim().is_empty());
    if let Some(line) = get("command_line").or_else(|| get("program")) {
        return format!("runs {line}");
    }
    let pid = get("polkit.caller-pid").or_else(|| get("polkit.subject-pid")).and_then(|p| p.parse::<u32>().ok());
    pid.and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()).map(|name| format!("asked by {}", name.trim())).unwrap_or_default()
}

/// The accounts that may say yes. Whoever sits here comes first, then root goes last.
fn may_answer(identities: &[(String, HashMap<String, OwnedVariant>)], me: u32) -> Vec<String> {
    let mut uids: Vec<u32> = identities.iter().filter(|(kind, _)| kind == "unix-user").filter_map(|(_, d)| u32::try_from(d.get("uid")?).ok()).collect();
    uids.sort_by_key(|uid| (*uid != me, *uid == 0, *uid));
    uids.dedup();
    uids.into_iter().filter_map(crate::pam::name_of).collect()
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedVariant>)>,
        #[zbus(header)] head: Header<'_>,
        #[zbus(connection)] bus: &Connection,
    ) -> Result<(), Refusal> {
        from_polkit(&head, bus).await?;
        // SAFETY: only a number
        let people = may_answer(&identities, unsafe { libc::getuid() });
        if people.is_empty() || cookie.contains(['\n', '\0']) {
            return Err(Refusal::Failed("nobody here could answer that".into()));
        }
        info!("polkit asks: {action_id}");
        let (answer, wait) = Answer::new();
        let message = if message.trim().is_empty() { action_id } else { message };
        let question = Question { cookie, message: plain(&message, 300), who: plain(&who_wants(&details), 200), people, answer };
        self.out.send(News::Ask(question)).map_err(|_| Refusal::Failed("RuneWM is about to end".into()))?;
        wait.await.ok_or(Refusal::Cancelled("it was closed".into()))
    }

    async fn cancel_authentication(&self, cookie: String, #[zbus(header)] head: Header<'_>, #[zbus(connection)] bus: &Connection) -> Result<(), Refusal> {
        from_polkit(&head, bus).await?;
        let _ = self.out.send(News::Cancel(cookie));
        Ok(())
    }
}

/// Nobody else gets to open this window.
async fn from_polkit(head: &Header<'_>, bus: &Connection) -> Result<(), Refusal> {
    let owner: String = call(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "GetNameOwner", &(NAME,)).await?;
    if head.sender().is_some_and(|s| s.as_str() == owner) { Ok(()) } else { Err(Refusal::Failed("only polkit may ask that".into())) }
}

/// Tells polkit about us, and again whenever it was started anew.
async fn serve(out: Sender<News>) -> zbus::Result<()> {
    let bus = Builder::system().serve_at(PATH, Agent { out: out.clone() }).build().await?;
    let session = match std::env::var("XDG_SESSION_ID") {
        Ok(id) if !id.is_empty() => id,
        // 0 is whoever asks
        _ => {
            let path: zbus::OwnedObjectPath = call(&bus, "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", "GetSessionByPID", &(0u32,)).await?;
            crate::bus::get(&crate::bus::props(&bus, "org.freedesktop.login1", path.as_str(), "org.freedesktop.login1.Session").await, "Id").unwrap_or_default()
        }
    };
    let register = async || -> zbus::Result<()> {
        let subject = ("unix-session", HashMap::from([("session-id", zbus::Variant::from(session.as_str()))]));
        let language = std::env::var("LC_ALL").or_else(|_| std::env::var("LC_MESSAGES")).or_else(|_| std::env::var("LANG")).unwrap_or_else(|_| "C".into());
        call(&bus, NAME, AUTHORITY.0, AUTHORITY.1, "RegisterAuthenticationAgent", &(subject, language, PATH)).await
    };
    let rule = format!("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='{NAME}'");
    call::<_, ()>(&bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "AddMatch", &(rule,)).await?;
    let mut letters = MessageStream::from(&bus);
    register().await?;
    let _ = out.send(News::Ready(bus.clone()));
    while let Some(Ok(letter)) = poll_fn(|cx| Pin::new(&mut letters).poll_next(cx)).await {
        let owner = letter.header().member().is_some_and(|m| m.as_str() == "NameOwnerChanged") && letter.message_type() == Type::Signal;
        if owner
            && let Ok((name, _, new)) = letter.body().deserialize::<(String, String, String)>()
            && name == NAME && !new.is_empty()
            && let Err(err) = register().await
        {
            warn!("polkit doesn't want us anymore: {err}");
        }
    }
    Ok(())
}

// ---- the one who checks it

/// The way to the helper. It only ends when it can't hear us anymore.
struct Shut(UnixStream);

impl Write for Shut {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> { self.0.write(data) }
    fn flush(&mut self) -> std::io::Result<()> { self.0.flush() }
}

impl Drop for Shut {
    fn drop(&mut self) {
        let _ = self.0.shutdown(std::net::Shutdown::Both);
    }
}

/// Both ends of a program that checks passwords, and the program itself if it is ours to look after.
pub type Ends = (Box<dyn Write>, Box<dyn Read + Send>, Option<std::process::Child>);

/// Starts polkit's helper for somebody. `test` is a stand-in for it.
fn helper(name: &str, cookie: &str, test: Option<std::ffi::OsString>) -> std::io::Result<Ends> {
    let run = |program: &std::ffi::OsStr| -> std::io::Result<Ends> {
        let mut child = Command::new(program).arg(name).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let mut to = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        let from = child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        writeln!(to, "{cookie}")?;
        Ok((Box::new(to), Box::new(from), Some(child)))
    };
    if let Some(program) = test {
        return run(&program);
    }
    match UnixStream::connect(SOCKET) {
        Ok(to) => {
            let from = to.try_clone()?;
            let mut to = Shut(to);
            write!(to, "{name}\n{cookie}\n")?;
            Ok((Box::new(to), Box::new(from), None))
        }
        Err(err) => match HELPERS.iter().find(|p| std::path::Path::new(p).exists()) {
            Some(program) => run(program.as_ref()),
            None => Err(err),
        },
    }
}

/// What the helper says, in our words.
pub fn word(line: &str) -> Option<Word> {
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let text = plain(&unescaped(rest), 200);
    Some(match word {
        "PAM_PROMPT_ECHO_OFF" | "PAM_PROMPT_ECHO_ON" => Word::Ask { secret: word.ends_with("OFF"), text: text.trim_end_matches([':', ' ']).into() },
        "PAM_ERROR_MSG" => Word::Warn(text),
        "PAM_TEXT_INFO" => Word::Tell(text),
        "SUCCESS" => Word::Yes,
        "FAILURE" => Word::No(String::new()),
        _ => return None,
    })
}

/// Undoes what C does to letters in a line: `\n`, `\"`, `\303\244`.
fn unescaped(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len());
    let mut from = text.bytes().peekable();
    while let Some(b) = from.next() {
        if b != b'\\' {
            out.push(b);
            continue;
        }
        match from.next() {
            Some(d @ b'0'..=b'7') => {
                let mut n = (d - b'0') as u32;
                for _ in 0..2 {
                    let Some(d) = from.next_if(|d| (b'0'..=b'7').contains(d)) else { break };
                    n = n * 8 + (d - b'0') as u32;
                }
                out.push(n as u8);
            }
            Some(b'n' | b'r' | b't' | b'b' | b'f' | b'v') => out.push(b' '),
            Some(other) => out.push(other),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---- what we do about it

impl Rune {
    /// Becomes the one who asks, or stops being it. In a window the desktop around us asks.
    pub fn start_asking(&mut self) {
        if self.session == Session::Guest || self.login.is_some() {
            return;
        }
        if self.config.look.ask.by == Asker::Other {
            self.asks.waiting.clear();
            self.stop_asking(false);
            return match self.asks.bus.take() {
                // the other one can only begin when we are gone
                Some(bus) => { std::thread::spawn(move || zbus::block_on(bus.close())); }
                None if !self.asks.started => self.start_other(),
                None => {}
            };
        }
        if self.asks.other {
            return self.say("It changes when you log in again", "The other program for passwords keeps asking until then.");
        }
        if std::mem::replace(&mut self.asks.started, true) {
            return;
        }
        let (out, news) = channel::channel();
        let added = self.handle.insert_source(news, |event, _, state| match event {
            channel::Event::Msg(News::Ready(bus)) => {
                state.asks.bus = Some(bus);
                // it may have been switched off meanwhile
                state.start_asking();
            }
            channel::Event::Msg(News::Ask(question)) => {
                state.asks.waiting.push_back(question);
                state.next_question();
            }
            channel::Event::Msg(News::Cancel(cookie)) => {
                state.asks.waiting.retain(|q| q.cookie != cookie);
                if state.asks.now.as_ref().is_some_and(|q| q.cookie == cookie) {
                    state.stop_asking(false);
                }
            }
            channel::Event::Msg(News::Over(err)) => {
                (state.asks.started, state.asks.bus) = (false, None);
                state.asks.waiting.clear();
                state.stop_asking(false);
                if let Some(err) = err {
                    info!("we don't ask for passwords: {err}");
                }
                if state.config.look.ask.by == Asker::Other {
                    state.start_other();
                }
            }
            channel::Event::Closed => {}
        });
        if added.is_ok() {
            std::thread::spawn(move || {
                let over = zbus::block_on(serve(out.clone())).err();
                let _ = out.send(News::Over(over));
            });
        }
    }

    /// The first program for this that is installed, if the user hasn't chosen one.
    fn start_other(&mut self) {
        let chosen = self.config.start.iter().any(|line| crate::config::AGENTS.iter().any(|a| line.contains(a)));
        if !std::mem::replace(&mut self.asks.other, true) && !chosen
            && let Some(program) = crate::config::AGENTS.iter().find(|a| crate::config::installed(a))
        {
            self.spawn(program);
        }
    }

    /// Opens the window for the next one who wants something.
    fn next_question(&mut self) {
        if self.asks.gate.is_some() {
            return;
        }
        let Some(question) = self.asks.waiting.pop_front() else { return };
        let (hear, heard) = channel::channel();
        if self.handle.insert_source(heard, |event, _, state| {
            if let channel::Event::Msg((number, word)) = event {
                state.gate_hears(number, word);
            }
        }).is_err() {
            return;
        }
        let (now, look) = (self.time(), &self.config.look);
        // as fast as a menu
        let mut gate = Gate::new(Why::Ask, hear, Run::new(now, look.menu_time as u32, look));
        let (me, nickname) = (crate::pam::me().unwrap_or_default(), &self.config.nickname);
        gate.people = question.people.iter().map(|name| Person {
            says: if *name == me && !nickname.is_empty() { nickname.clone() } else { real_name(name) }, picture: None, name: name.clone(),
        }).collect();
        (gate.message, gate.wanted) = (question.message.clone(), question.who.clone());
        gate.early = self.session != Session::Test && crate::pam::without_typing("polkit-1");
        let early = gate.early;
        self.asks.now = Some(question);
        self.asks.gate = Some(gate);
        if !self.lock.on {
            self.clear_way();
        }
        if early {
            self.ask_guard(Door::Ask);
        }
        self.refocus();
        self.pointer_moved();
        self.queue_redraw();
    }

    /// The window goes, and polkit hears about it: it was the right password, or nobody wanted to say.
    pub fn stop_asking(&mut self, right: bool) {
        let Some(mut gate) = self.asks.gate.take() else { return };
        gate.close();
        let (now, look) = (self.time(), &self.config.look);
        let there = gate.came.at(now);
        self.asks.gone = Some((gate, Run::new(now, look.menu_time as u32, look).after(1.0 - there)));
        // without an answer it hears that nobody wanted to
        if let Some(question) = self.asks.now.take().filter(|_| right) {
            question.answer.send(());
        }
        self.refocus();
        self.pointer_moved();
        self.queue_redraw();
        self.next_question();
    }

    /// The program that checks this one's password.
    pub fn ask_helper(&self, name: &str) -> std::io::Result<Ends> {
        let test = if self.session == Session::Test { std::env::var_os("RUNEWM_POLKIT") } else { None };
        // never the real one from a test: three wrong passwords lock the account
        if self.session == Session::Test && test.is_none() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        let cookie = self.asks.now.as_ref().map(|q| q.cookie.as_str()).unwrap_or_default();
        helper(name, cookie, test)
    }

    /// The window and the shade below it.
    pub fn ask_elements(&mut self, renderer: &mut GlesRenderer, now: Duration, out: &mut Vec<Elem>) {
        self.asks.gone.take_if(|(_, run)| run.over(now));
        if self.asks.gate.is_none() && self.asks.gone.is_none() {
            return;
        }
        let (screen, pointer) = (self.output_size(), self.pointer.current_location().to_i32_floor());
        let Self { asks, config, fonts, fx, moving, ui, .. } = self;
        let Some(fx) = fx.as_ref() else { return };
        let look = &config.look;
        let gone = asks.gone.as_mut().map(|(gate, run)| (gate, 1.0 - run.at(now), look.calmed(look.ask.close.unwrap_or(look.menus().1))));
        let here = asks.gate.as_mut().map(|gate| { let t = gate.came.at(now); (gate, t, look.calmed(look.ask.open.unwrap_or(look.menus().0))) });
        let mut shade = 0.0f32;
        for (gate, t, effect) in here.into_iter().chain(gone) {
            *moving |= gate.draw(config, fonts, screen, now, ui.caps, &ui.language) || t < 1.0;
            let area = smithay::utils::Rectangle::new(gate.panel.1, gate.panel.0.size().into());
            let mut pen = Pen { renderer, fonts, fx, look, now, screen, turning: false, carried: None, pointer };
            let course = pen.course(look.menu_from, area, None, Some(gate.came));
            pen.appear(effect, course, &gate.panel.0.buffer, area, t, out);
            shade = shade.max(t);
        }
        if shade > 0.0 && look.ask.dim > 0 {
            out.push(solid(&asks.shade.0, smithay::utils::Rectangle::from_size(screen), look.theme.background, shade * look.ask.dim as f32 / 100.0, (shade * 255.0) as usize));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_helper_says() {
        assert_eq!(word("PAM_PROMPT_ECHO_OFF Password: "), Some(Word::Ask { secret: true, text: "Password".into() }));
        assert_eq!(word("PAM_PROMPT_ECHO_ON Pin\\303\\244:"), Some(Word::Ask { secret: false, text: "Pinä".into() }));
        assert_eq!(word("PAM_ERROR_MSG It\\'s \\\"locked\\\"\\nfor 10\\\\2 min"), Some(Word::Warn("It's \"locked\" for 10\\2 min".into())));
        assert_eq!((word("SUCCESS"), word("FAILURE"), word("hello")), (Some(Word::Yes), Some(Word::No(String::new())), None));
        for odd in ["\\", "\\777", "\\9", "a\\", ""] {
            unescaped(odd);
        }
    }

    #[test]
    fn what_is_shown() {
        let details = |all: &[(&str, &str)]| all.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
        assert_eq!(who_wants(&details(&[("program", "/usr/bin/true"), ("command_line", "/usr/bin/true --now"), ("polkit.caller-pid", "1")])), "runs /usr/bin/true --now");
        assert_eq!(who_wants(&details(&[("polkit.caller-pid", &std::process::id().to_string())])).split(' ').next(), Some("asked"));
        assert_eq!(who_wants(&details(&[("polkit.caller-pid", "x")])), "");
        assert_eq!(plain("a\n\n\u{1b}[31mb\tc", 99), "a [31mb c");
        assert_eq!(plain(&"x".repeat(50), 10).chars().count(), 10);
    }

    #[test]
    fn who_may_say_yes() {
        let user = |uid: u32| ("unix-user".to_string(), HashMap::from([("uid".to_string(), zbus::Variant::from(uid).try_to_owned().unwrap())]));
        // SAFETY: only a number
        let me = unsafe { libc::getuid() };
        let all = may_answer(&[user(0), user(me), user(me), ("unix-group".into(), HashMap::new()), user(4_000_000_000)], me);
        assert_eq!(all.last().map(String::as_str), Some("root"));
        assert!(all.len() == if me == 0 { 1 } else { 2 }, "{all:?}");
        assert!(crate::config::Config::default().look.ask.by == Asker::Own);
    }
}
