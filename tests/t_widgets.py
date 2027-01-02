"""The widgets that do something: the list, the timer, the weather and the shortcuts."""
import os, re, time

from nest import fakes

NEW = "start =\nwallpaper = stars\nsnow = off\nanimations = off\nicons = off\n"
RIGHT = 0x111
# never the real one: it answers what the test wants, and writes down what it was asked
CURL = r'''#!/bin/sh
for a; do u=$a; done
echo "$u" >> "$HOME/asked"
[ -e "$HOME/offline" ] && exit 6
case "$u" in
*geocoding*name=Nowhere*) echo '{"generationtime_ms":0.4}';;
*geocoding*) echo '{"results":[{"id":1,"name":"Hanoi","latitude":21.0245,"longitude":105.84117}]}';;
*) cat "$HOME/sky";;
esac
'''
SKY = """latitude,longitude
21,105

time,temperature_2m (C),apparent_temperature (C),relative_humidity_2m (%),weather_code (wmo code),wind_speed_10m (km/h),is_day ()
2027-01-01T12:45,18.2,17.4,72,61,9.4,1

time,weather_code (wmo code),temperature_2m_max (C),temperature_2m_min (C)
2027-01-01,3,19.8,14.8
2027-01-02,61,17.0,-0.3
2027-01-03,0,21.0,13.3
2027-01-04,95,24.4,18.0
"""
TODO = "# Home\n- [x] make a list\n- [ ] water the plants\n\nbuy bread\n"


def home(n):
    return n.dir / "home"


def todo(n):
    return home(n) / ".config/runewm/todo.txt"


def before(n):
    (n.dir / "bin/curl").write_text(CURL)
    (n.dir / "bin/curl").chmod(0o755)
    (home(n) / "sky").write_text(SKY)
    todo(n).parent.mkdir(parents=True, exist_ok=True)
    todo(n).write_text(TODO)


def do(n, *what):
    n.msg("do", *what)


def buttons(n):
    n.state()
    return [tuple(map(int, v[:4])) for k, v in n.raw.items() if k.startswith("widget-button")]


def box(n, name):
    n.state()
    return tuple(map(int, n.raw[f"widget-{name}"][:4])) if f"widget-{name}" in n.raw else None


def press(n, i, button=0x110):
    x, y, w, h = buttons(n)[i]
    n.click(x + w / 2, y + h / 2, button)


def asked(n):
    path = home(n) / "asked"
    return path.read_text().splitlines() if path.exists() else []


def test_list(n):
    n.until(lambda: len(buttons(n)) == 5, f"three things, add and clear: {buttons(n)}")
    press(n, 1)
    n.until(lambda: "- [x] water the plants" in todo(n).read_text(), "it to be done")
    press(n, 1)
    n.until(lambda: "- [ ] water the plants" in todo(n).read_text(), "it to be open again")
    # a line without a box gets one, and nothing else in the file changes
    press(n, 2)
    n.until(lambda: todo(n).read_text() == TODO.replace("buy bread", "[x] buy bread"), "the bread")
    # one after another, until nothing is written
    press(n, 3)
    n.until(lambda: n.menu(), "a line to write in")
    for word in "feed", "nap":
        n.until(lambda: n.menu(), "the line to be there again")
        [n.keys(c) for c in word]
        n.keys("enter")
        n.until(lambda: todo(n).read_text().endswith(f"- [ ] {word}\n"), f"{word}, got {todo(n).read_text()!r}")
        n.still()
    n.keys("enter")
    n.until(lambda: not n.menu(), "it to close")
    # what is done goes, the rest stays
    n.still()
    press(n, -1)
    n.until(lambda: "[x]" not in todo(n).read_text() and "water the plants" in todo(n).read_text(), "only what is open")
    assert todo(n).read_text().startswith("# Home\n")
    # somebody else changes the file
    todo(n).write_text("one\n")
    n.until(lambda: len(buttons(n)) == 2, "one thing and add")
    # done things can be hidden
    do(n, "set", "widget_todo_done", "off")
    press(n, 0)
    n.until(lambda: len(buttons(n)) == 2 and todo(n).read_text() == "[x] one\n", "only add and clear")


def test_list_files(n):
    # there is none yet: adding makes it
    n.until(lambda: len(buttons(n)) == 1, "only add")
    press(n, 0)
    n.until(lambda: n.menu(), "a line to write in")
    n.keys("a"), n.keys("enter"), n.keys("esc")
    n.until(lambda: todo(n).exists() and todo(n).read_text() == "- [ ] a\n", "a new file")
    # a link stays a link
    real = home(n) / "real.md"
    real.write_text("- [ ] linked\n")
    todo(n).unlink(), todo(n).symlink_to(real)
    # the file is looked at every other second; a click on what is gone by then changes nothing
    n.until(lambda: len(buttons(n)) == 2, "the new line, or the click goes to add")
    press(n, 0), time.sleep(.3)
    assert real.read_text() == "- [ ] linked\n"
    # the last look may have been at the old file, and may arrive only now
    time.sleep(2.5)
    press(n, 0)
    n.until(lambda: real.read_text() == "- [x] linked\n", "the real file")
    assert todo(n).is_symlink()
    # one that can't be read as text, or is far too long, is left alone
    n.expected += ["can't be changed"]
    real.write_bytes(b"\xff\xfe\x00bad")
    time.sleep(2.5)
    press(n, -1), time.sleep(.4)
    if n.menu():
        n.keys("b"), n.keys("enter"), time.sleep(.5)
        n.keys("esc")
    assert real.read_bytes() == b"\xff\xfe\x00bad", real.read_bytes()
    # it stays as secret as it was, and keeps the line ends of Windows
    real.write_bytes(b"- [ ] one\r\ntwo\r\n"), real.chmod(0o600)
    time.sleep(2.5)
    press(n, 0)
    n.until(lambda: real.read_bytes() == b"- [x] one\r\ntwo\r\n", real.read_bytes())
    assert real.stat().st_mode & 0o777 == 0o600, oct(real.stat().st_mode)
    # one that nobody may write
    real.parent.chmod(0o555)
    press(n, 1), time.sleep(.5)
    real.parent.chmod(0o755)
    assert real.read_bytes() == b"- [x] one\r\ntwo\r\n"
    n.state()


def test_timer(n):
    says = lambda: n.msg("state")
    notes = lambda: [l for l in says().splitlines() if l.startswith("note ") or l.startswith("note-")]
    do(n, "timer")
    n.still()
    x, y, w, h = box(n, "timer")
    shot = lambda: n.pixels(x + 10, y + 26, w - 20, 100)
    first = shot()
    n.until(lambda: shot() != first, "it to run", 4)
    # it stands still when it is told to
    do(n, "timer"), time.sleep(.3)
    first = shot()
    time.sleep(1.3)
    assert shot() == first, "it ran on"
    # from the start again, by its buttons
    press(n, 1), press(n, 0)
    n.until(lambda: shot() != first, "it to run again", 4)
    do(n, "timer reset")
    n.still()
    assert box(n, "timer") == (x, y, w, h)


def test_timer_rings(n):
    log = home(n) / "rang"
    n.app("w"), n.settle()
    do(n, "timer")
    n.until(lambda: log.exists(), "the end of a minute", 70)
    # quiet or not, whoever starts a timer wants to hear of it
    n.until(lambda: any(l.startswith("note") for l in n.msg("state").splitlines()), "a note")
    assert log.read_text() == "timer\n"


def test_weather(n):
    x, y, w, h = box(n, "weather")
    assert not asked(n), "nobody has said where"
    # the button asks for a place
    press(n, 0)
    n.until(lambda: n.menu(), "a line to write in")
    for c in "hanoi":
        n.keys(c)
    n.keys("enter")
    n.until(lambda: len(asked(n)) == 2, "two questions")
    where, sky = asked(n)
    assert "name=hanoi&" in where and "latitude=21.0245&longitude=105.84117" in sky and "fahrenheit" not in sky
    assert n.msg("get", "widget_weather_place").strip() == "hanoi"
    n.until(lambda: box(n, "weather")[3] > h + 60, "the weather")
    tall = box(n, "weather")
    # asked a moment ago, it isn't asked again
    do(n, "set", "widget_weather", "off"), do(n, "set", "widget_weather", "topright")
    n.until(lambda: box(n, "weather") and box(n, "weather")[3] == tall[3], "the same weather")
    assert len(asked(n)) == 2, asked(n)
    # other degrees are another question
    do(n, "set", "widget_weather_units", "fahrenheit")
    n.until(lambda: len(asked(n)) == 4 and "temperature_unit=fahrenheit&wind_speed_unit=mph" in asked(n)[3], "miles")
    # an old answer is shown while there is no internet
    cache = next(home(n).rglob("runewm/weather"))
    # the answer comes a moment after the question, and would make it new again
    n.until(lambda: cache.read_text().startswith("hanoi\tfahrenheit"), "the answer")
    os.utime(cache, (time.time() - 3 * 3600,) * 2)
    (home(n) / "offline").write_text("")
    do(n, "set", "widget_weather", "off"), do(n, "set", "widget_weather", "topright")
    n.until(lambda: len(asked(n)) == 5, "another try")
    time.sleep(.4)
    assert box(n, "weather")[3] == tall[3]
    # and a very old one isn't
    os.utime(cache, (time.time() - 9 * 3600,) * 2)
    do(n, "set", "widget_weather", "off"), do(n, "set", "widget_weather", "topright")
    n.until(lambda: box(n, "weather") and box(n, "weather")[3] < tall[3] - 60, "the truth")
    (home(n) / "offline").unlink()
    # a place that is none has a button to choose another one
    do(n, "set", "widget_weather_place", "Nowhere")
    n.until(lambda: len(buttons(n)) == 1, "a way out")
    # numbers are enough, and whatever is typed is only a word
    do(n, "set", "widget_weather_place", "21.03,105.85")
    n.until(lambda: "latitude=21.03&longitude=105.85" in asked(n)[-1], asked(n))
    do(n, "set", "widget_weather_place", "a'; touch \"$HOME/bad\"; '&x=1")
    n.until(lambda: "name=a%27%3B%20touch" in "\n".join(asked(n)[-2:]), asked(n))
    assert not (home(n) / "bad").exists()
    # nonsense from the service breaks nothing
    (home(n) / "sky").write_text("<html>\0oops,,,\n\ntime,\n")
    do(n, "set", "widget_weather_place", "Paris"), time.sleep(.5)
    n.state()
    # off is off
    count = len(asked(n))
    do(n, "set", "widget_weather", "off"), do(n, "set", "widget_weather_place", "Rome"), time.sleep(.5)
    assert len(asked(n)) == count


def test_shortcuts(n):
    x, y, w, h = box(n, "keys")
    # another shortcut is on it at once, and one that is gone isn't
    do(n, "set", "widget_keys_show", "apps, lock, dock 3, no such thing")
    n.until(lambda: box(n, "keys")[3] < h, "a shorter list")
    small = box(n, "keys")[3]
    (home(n) / ".config/runewm/config").open("a").write("bind = super+l =\n")
    n.until(lambda: box(n, "keys")[3] < small, "one less")
    x, y, w, h = box(n, "keys")
    n.click(x + w / 2, y + h / 2)
    n.until(lambda: "settings" in n.msg("state"), "the settings")


def test_menus(n):
    # all of them can be put there and taken away with the mouse
    for name, title in ("todo", "To do"), ("timer", "Timer"), ("weather", "Weather"), ("keys", "Shortcuts"):
        n.click(960, 1000, RIGHT)
        for want in "Widgets", title:
            n.until(lambda: any(t[1:].strip().startswith(want) for *_, t in n.menu()), f"{want} in {n.menu()}")
            spot = next((x, y) for x, y, t in n.menu() if t[1:].strip().startswith(want))
            n.click(*spot), time.sleep(.2)
        n.until(lambda: box(n, name), name)
        n.keys("esc"), n.until(lambda: not n.menu(), "it to close")
        n.still()
    x, y, w, h = box(n, "weather")
    n.click(x + w / 2, y + 10, RIGHT)
    n.until(lambda: any("Another place" in t for *_, t in n.menu()), n.menu())


test_list.nest = dict(config=NEW + "widget_todo = topleft\n", before=before)
test_list_files.nest = dict(config=NEW + "widget_todo = topleft\n", before=lambda n: (before(n), todo(n).unlink()))
test_timer.nest = dict(config=NEW + "widget_timer = middle\n", before=before)
test_timer_rings.nest = dict(config=NEW + "widget_timer_minutes = 1\nquiet = on\non = timer echo \"$RUNEWM_EVENT\" >> ~/rang\n", before=before)
test_weather.nest = dict(config=NEW + "widget_weather = topright\n", before=before)
test_shortcuts.nest = dict(config=NEW + "widget_keys = middle\n", before=before)
test_menus.nest = dict(config=NEW, before=before)
