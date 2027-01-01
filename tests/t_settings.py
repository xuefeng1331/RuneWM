"""The settings window, and what people can make themselves: rules, parts of the bar, themes, frames, letters."""

import subprocess
import time

from nest import KEYS, LEFT
from t_look import by, clicks_land, config

NEW = "start =\nanimations = off\nrepeat_delay = 2000\n"
SHIFTED = {":": "semicolon", "+": "equal", "%": "5", "|": "backslash", "<": "comma", ">": "dot", "*": "8", "#": "3", "_": "minus", '"': "apostrophe", "~": "grave"}
PLAIN = {" ": "space", "-": "minus", "=": "equal", ".": "dot", ",": "comma", "/": "slash", ";": "semicolon"}


def write(n, text):
    for c in text:
        if c in SHIFTED:
            n.keys("shift", SHIFTED[c])
        else:
            n.keys(PLAIN.get(c, c))


def rows(n):
    return [text for _, _, text in n.menu()]


def spot(n, name):
    """a button of the marked line, or a page"""
    lines = [l.split(" ", 3) for l in n.msg("state").splitlines() if l.startswith("button")]
    x, y, found = next(((int(x), int(y), text) for _, x, y, text in lines if text.startswith(name)), (0, 0, ""))
    assert found, (name, lines)
    return x, y, found


def buttons(n):
    return [l.split(" ", 3)[3] for l in n.msg("state").splitlines() if l.startswith("button")]


def press(n, name):
    n.click(*spot(n, name)[:2])


def mark(n, text):
    """a click on the name of a setting, which may be further down"""
    def look():
        return next((r for r in n.menu() if r[2][2:].startswith(text)), None)
    row = look()
    while not row:
        before = rows(n)
        n.go(*n.menu()[1][:2])  # over the pages the wheel goes through them
        n.msg("axis", 1)
        assert rows(n) != before, f"no {text} in {before}"
        row = look()
    x, y, _ = row
    n.click(x - 100, y)
    assert any(r.startswith(f"* {text}") for r in rows(n)), rows(n)


def choose(n, text):
    """a click on a line that opens the window for pictures"""
    look = lambda: next((r for r in n.menu() if r[2][2:].startswith(text)), None)
    for _ in range(40):
        if look():
            break
        n.go(*n.menu()[1][:2]), n.msg("axis", 1)
    n.click(*look()[:2]), n.still()
    if n.raw_line("menu")[1] != "Choose":
        # a click beside the button only marks the line
        press(n, "press"), n.still()
    assert n.raw_line("menu")[1] == "Choose", n.menu()


def value(n, text):
    return next(r[2:].removeprefix(text).strip() for r in rows(n) if r[2:].startswith(text))


def saved(n):
    return config(n).read_text().splitlines()


def test_panel_by_mouse(n):
    n.app("a")
    n.click(*n.bar("settings"))
    press(n, "page Windows")
    assert value(n, "Frame style") == "round", rows(n)
    mark(n, "Gap between windows")
    before = by(n.state())["a"].content
    press(n, "more")
    assert value(n, "Gap between windows") == "10" and "gaps = 10" in saved(n)
    n.until(lambda: by(n.state())["a"].content[0] == before[0] + 1, "the window to move with it")
    # pulling the track, as far as it goes and further
    x, y, text = spot(n, "track")
    left = x - int(text.split()[1]) // 2
    n.go(left + 1, y), n.msg("button", LEFT, 1)
    assert value(n, "Gap between windows") == "0", rows(n)
    n.go(x, y)
    assert value(n, "Gap between windows") == "20", rows(n)
    n.go(1900, 1000)
    assert value(n, "Gap between windows") == "40", rows(n)
    n.msg("button", LEFT, 0), n.go(left, y)
    assert value(n, "Gap between windows") == "40", "it was let go"
    # the switch, and a click beside the window
    mark(n, "Mouse picks")
    press(n, "press")
    assert "follow_mouse = off" in saved(n)
    close = spot(n, "close")[:2]
    n.click(20, 1000)
    assert "keys=false" in n.raw_line("settings")
    n.click(*close)
    assert not n.menu()
    n.settle()


def test_panel_by_keyboard(n):
    n.app("a")
    n.keys("super", "comma")
    n.keys("tab"), n.keys("tab"), n.keys("tab"), n.keys("tab")
    assert value(n, "Frame style") == "round", rows(n)
    for _ in range(5):
        n.keys("shift", "tab")
    assert "- Open the file" in rows(n) and any(r.startswith("- RuneWM: ") for r in rows(n)), rows(n)
    # what is typed looks for it on every page
    write(n, "gap between windows")
    assert rows(n)[1] == "* Gap between windows 8", rows(n)
    n.keys("enter"), n.keys("ctrl", "u"), write(n, "17"), n.keys("enter")
    assert "gaps = 17" in saved(n)
    n.keys("enter"), n.keys("ctrl", "u"), write(n, "99"), n.keys("enter")
    assert any(r.startswith("wrong ") for r in rows(n)) and any(r == "typing 99|" for r in rows(n)), rows(n)
    assert "gaps = 17" in saved(n)
    # only what is open on top of them keeps the settings open, and not what was looked for
    n.keys("esc")
    assert n.menu() and not any("typing" in r for r in rows(n))
    n.keys("esc")
    assert not n.menu()
    n.keys("super", "comma")
    write(n, "sigil"), n.keys("enter"), n.keys("ctrl", "u"), write(n, "my own = desk"), n.keys("enter")
    assert "signature = my own = desk" in saved(n)
    n.keys("delete"), n.keys("enter")
    assert not any(l.startswith("signature") for l in saved(n)), saved(n)
    n.keys("esc"), n.keys("esc")
    n.settle()


def test_files_in_files(n):
    """Settings in more than one file: all of them are watched, and what is changed in RuneWM still counts."""
    get = lambda key: n.msg("get", key).splitlines()
    home = config(n).parent
    (home / "rice").mkdir()
    (home / "rice/look.conf").write_text("gaps = 20\n$pink = #ff9ec4\nbind = super+g = run true\n")
    config(n).write_text(NEW + "gaps = 2\naccent = $pink\n$pink = #000000\ninclude = rice\ninclude = later.conf\n")
    n.until(lambda: get("gaps") == ["20"], "the other file")
    assert get("accent") == ["#ff9ec4"] and get("bind") == ["super+g = run true"]
    # a change in it, a new one in the folder, one that wasn't there, and its own folder
    (home / "rice/look.conf").write_text("gaps = 22\n")
    n.until(lambda: get("gaps") == ["22"] and get("accent") == ["#000000"], "a change")
    (home / "rice/z.conf").write_text("gaps = 24\n")
    n.until(lambda: get("gaps") == ["24"], "a new one")
    (home / "later.conf").write_text("gaps = 26\ninclude = deep/er.conf\n")
    n.until(lambda: get("gaps") == ["26"], "the one that came later")
    # what is changed here goes below all that
    n.msg("do", "set", "gaps", "6")
    n.until(lambda: get("gaps") == ["6"], "our own")
    n.msg("do", "set", "gaps", "8")
    n.until(lambda: get("gaps") == ["8"], "our own again")
    assert saved(n)[-1] == "gaps = 8" and sum(l.startswith("gaps") for l in saved(n)) == 1, saved(n)
    assert (home / "later.conf").read_text().startswith("gaps = 26"), "other files are left alone"
    # one that is gone, and one that goes in circles: a message, and the rest still counts
    (home / "rice/z.conf").write_text("include = z.conf\nborder = 3\n")
    n.until(lambda: get("border") == ["3"] and "z.conf" in n.msg("state"), "the message")


def test_own_colours_become_a_theme(n):
    n.keys("super", "comma")
    write(n, "accent"), n.keys("enter")
    assert rows(n)[1].startswith("* Hue"), rows(n)
    n.keys("end"), n.keys("enter"), n.keys("ctrl", "u"), write(n, "ff0000"), n.keys("enter")
    assert "accent = #ff0000" in saved(n)
    n.keys("esc"), n.keys("ctrl", "u"), n.keys("tab"), n.keys("end")
    write_name = lambda name: (n.keys("enter"), write(n, name), n.keys("enter"))
    assert "* Save the colors" in str(rows(n)), rows(n)
    write_name("berry")
    assert "theme = berry" in saved(n) and not any(l.startswith("accent") for l in saved(n)), saved(n)
    n.keys("home")
    assert value(n, "Theme") == "berry", rows(n)
    mark(n, "Accent")
    assert value(n, "Accent") == "#ff0000", rows(n)
    # whoever writes the file by hand sees it at once
    file = n.dir / "home/.config/runewm/themes/berry"
    file.write_text(file.read_text().replace("#ff0000", "#00ff00"))
    n.until(lambda: value(n, "Accent") == "#00ff00", "the theme to be read again")
    write(n, "accent"), n.keys("enter"), n.keys("right")
    assert any(l.startswith("accent = #") for l in saved(n))
    n.keys("delete"), n.keys("enter")
    assert "accent =" in saved(n) or not any(l.startswith("accent") for l in saved(n)), saved(n)
    assert value(n, "Accent") == "#00ff00", rows(n)


def test_shortcut_recorder(n):
    n.app("a")
    n.keys("super", "comma")
    press(n, "page Shortcuts")
    n.keys("enter")
    write(n, "run echo g >> ran"), n.keys("enter")
    assert "listening for run echo g >> ran" in rows(n), rows(n)
    # keys that do something elsewhere don't do it now
    n.keys("super", "w")
    assert any(r.startswith("says super+w did this before: browser") for r in rows(n)), rows(n)
    assert "bind = super+w = run echo g >> ran" in saved(n), saved(n)
    n.keys("esc")
    if n.menu():
        n.keys("esc")
    n.keys("super", "w")
    n.until(lambda: (n.dir / "home/ran").exists(), "the new shortcut")
    # another key for it, then none
    n.keys("super", "comma")
    write(n, "echo g"), n.keys("enter"), n.keys("super", "g")
    assert "bind = super+g = run echo g >> ran" in saved(n), saved(n)
    n.keys("delete")
    assert not any("echo g" in l for l in saved(n)), saved(n)
    n.keys("esc"), n.keys("esc")
    n.settle()


def test_lists(n):
    n.app("a", "--fixed", "300x200")
    n.keys("super", "comma")
    press(n, "page Bar")
    assert not any("Add module" in r for r in rows(n)), "only runesmiths see this"
    # a page with nothing else says so, and leads there
    press(n, "page Rules")
    assert "Everything here is for runesmiths" in str(rows(n)) and not any("Add" in r for r in rows(n)), rows(n)
    press(n, "top runesmith")
    assert "runesmith = on" in saved(n) and any("Add" in r for r in rows(n)), rows(n)
    # the list has rules for the app that was in front
    n.keys("home"), n.keys("enter")
    assert any(text.startswith("pick ") and text.endswith(" always floats") for text in buttons(n)), buttons(n)
    write(n, "title:b float at 0 0"), n.keys("enter")
    assert "rule = title:b float at 0 0" in saved(n), saved(n)
    n.keys("esc")
    b = n.app("b")
    assert "floating" in b.flags and (b.x, b.y) == (0, 2), b
    n.keys("super", "comma")
    press(n, "page Bar")
    n.keys("end"), n.keys("up"), n.keys("enter")
    write(n, "hey 60 echo hello"), n.keys("enter")
    assert "module = hey 60 echo hello" in saved(n), saved(n)
    # a new one goes into the bar by itself, and out again with its line
    assert any(l.startswith("bar_right = hey ") for l in saved(n)), saved(n)
    n.keys("end"), n.keys("enter"), n.keys("end"), write(n, "touch poked"), n.keys("enter")
    assert "module_click = hey touch poked" in saved(n), saved(n)
    n.until(lambda: n.state() is not None and "bar-own0" in n.raw, "it to show")
    n.keys("esc")
    n.click(*n.bar("own0"))
    n.until(lambda: (n.dir / "home/poked").exists(), "the click on it")
    # whatever is said about it goes with it, and nothing else does
    config(n).write_text(config(n).read_text() + "part_icon = hey ᚱ\npart_text = hey ({})\npart_color = hey #ff0000\npart_click = hey right run touch x\npart_icon = clock ᚲ\n")
    n.until(lambda: "clock ᚲ" in n.msg("get", "part_icon"), "the file to be read")
    n.keys("super", "comma")
    press(n, "page Bar")
    mark(n, "module hey")
    press(n, "remove")
    assert not any("hey" in l for l in saved(n)) and "part_icon = clock ᚲ" in saved(n), saved(n)
    n.until(lambda: n.state() is not None and "bar-own0" not in n.raw, "it to leave the bar")


def test_click_away(n):
    """a click on nothing closes a list or a field, and only then the settings"""
    n.keys("super", "comma")
    press(n, "page Animations")
    n.msg("do", "set", "animations", "on")
    open_lists = lambda: [r for r in rows(n) if r.startswith("list")]
    x, y, w, h = [int(v) for v in n.raw_line("menu")[2:]]
    # a free place in the window, one outside of it, and the field itself once more
    for away in [(x + w - 14, y + h - 14), (5, 700), None]:
        mark(n, "Open with")
        press(n, "field")
        assert open_lists(), rows(n)
        n.still()
        n.click(*away) if away else press(n, "field")
        assert not open_lists() and n.menu(), (away, rows(n))
        assert "open =" not in saved(n), saved(n)
    # what was typed into a field counts
    press(n, "page Bar")
    mark(n, "Clock")
    press(n, "field"), write(n, "abc")
    n.click(5, 700)
    assert "clock = abc" in saved(n) and n.menu(), saved(n)
    # they are a window, and stay
    n.click(5, 700)
    assert n.menu()


def test_pick_from_a_list(n):
    n.keys("super", "comma")
    press(n, "page Animations")
    n.msg("do", "set", "animations", "on")
    mark(n, "Open with")
    press(n, "field")
    assert [b for b in buttons(n) if b.startswith("pick")] == ["pick ᚱᚢᚾᛖᛋ", "pick unroll", "pick glitch", "pick pop", "pick slide", "pick fade", "pick shader", "pick off"], buttons(n)
    n.still()
    press(n, "pick fade")
    assert "open = fade" in saved(n) and not any(r.startswith("list") for r in rows(n)), rows(n)
    # nothing can be written there: letters go to the line they begin, and a click beside it changes nothing
    n.keys("enter"), write(n, "po")
    assert "list of 8: pop" in rows(n) and not any("typing" in r for r in rows(n)), rows(n)
    press(n, "page Bar")
    assert "open = fade" in saved(n) and value(n, "Place") == "top", rows(n)
    press(n, "page Animations")
    mark(n, "Open with")
    n.keys("enter"), write(n, "sl"), n.keys("enter")
    assert "open = slide" in saved(n), saved(n)
    n.keys("enter"), n.keys("esc")
    assert n.menu() and not any(r.startswith("list") for r in rows(n)), rows(n)
    # one that isn't as it was at first goes back with a click
    press(n, "page Bar")
    n.msg("do", "set", "bar_workspaces", "7")
    mark(n, "Workspaces shown")
    press(n, "reset")
    assert buttons(n)[-3:] == ["pick Only Workspaces shown", "pick The page Bar  (1 changed)", "pick Everything  (4 changed)"], buttons(n)
    press(n, "pick Only Workspaces shown")
    assert "bar_workspaces = 7" not in saved(n) and value(n, "Workspaces shown") == "5", saved(n)
    # the switch for the lines under the settings, which makes room for more
    press(n, "page Bar")

    def tall():
        at = next(i for i, r in enumerate(rows(n)) if r[2:].startswith("Place"))
        return n.menu()[at + 1][1] - n.menu()[at][1]
    before = tall()
    press(n, "top descriptions")
    assert "descriptions = off" in saved(n) and (before, tall()) == (56, 34), (before, tall())


def test_reset(n):
    """one button for all of it: a page, everything, and the way back; a screen nobody can read never stays"""
    before = saved(n)
    for key, value_ in dict(gaps=20, radius=4, signature="me", icons_size=96).items():
        n.msg("do", "set", key, str(value_))
    mine = saved(n)
    n.msg("do", "settings windows"), n.still()
    press(n, "reset"), press(n, "pick The page Windows  (2 changed)")
    get = lambda key: n.msg("get", key).strip().split(" = ")[-1]
    assert (get("gaps"), get("radius"), get("signature"), get("icons_size")) == ("8", "10", "me", "96"), saved(n)
    # taken back, word for word, and only once
    press(n, "reset"), press(n, "pick Undo the last reset")
    assert saved(n) == mine
    press(n, "reset")
    assert not any("Undo" in b for b in buttons(n)), buttons(n)
    # everything asks first
    press(n, next(b for b in buttons(n) if b.startswith("pick Everything")))
    assert saved(n) == mine
    press(n, "pick No, leave it as it is")
    assert saved(n) == mine
    config(n).write_text("scale = 1.5\n" + config(n).read_text())
    n.until(lambda: get("scale") == "1.5", "the scale"), n.still()
    press(n, "reset"), press(n, next(b for b in buttons(n) if b.startswith("pick Everything"))), press(n, "pick Yes, shortcuts and programs too"), n.still()
    assert (get("gaps"), get("signature"), get("icons_size"), get("scale")) == ("8", "雪風", "64", "1") and not any(l.startswith("start") for l in saved(n)), saved(n)
    assert "Keep the screen like this?" in n.msg("state")
    assert (n.dir / "home/.local/state/runewm/before-reset").read_text().count("\n") > len(before)


def test_undo_loses_nothing(n):
    """words, other files and comments are back after a reset, although something was set meanwhile"""
    get = lambda key: n.msg("get", key).strip().split(" = ")[-1]
    (n.dir / "home/.config/runewm/rice.conf").write_text("radius = 4\naccent = #00ff00\n")
    mine = "# my own words\n$pink = #ff9ec4\ninclude = rice.conf\naccent2 = $pink\n" + config(n).read_text()
    config(n).write_text(mine)
    n.until(lambda: get("radius") == "4" and get("accent2") == "#ff9ec4", "the file to be read"), n.still()
    # a color from the other file goes back to the one of the theme, whichever that is
    n.msg("do", "set theme nord"), n.still(), n.msg("do", "settings theme"), n.still()
    mark(n, "Accent"), press(n, "reset"), press(n, "pick Only Accent")
    assert "accent =" in saved(n) and get("accent") not in ("#00ff00", "#9fd8ff"), (get("accent"), saved(n))
    press(n, "reset"), press(n, "pick Undo the last reset")
    assert get("accent") == "#00ff00", saved(n)
    n.msg("do", "set theme"), n.still()
    whole = saved(n)
    press(n, "reset"), press(n, next(b for b in buttons(n) if b.startswith("pick Everything"))), press(n, "pick Yes, shortcuts and programs too"), n.still()
    assert get("radius") == "10" and not any("pink" in l for l in saved(n))
    n.msg("do", "set gaps 17"), n.still()
    press(n, "reset"), press(n, "pick Undo the last reset"), n.still()
    now = saved(n)
    assert [l for l in whole if l not in now] == [] and (get("gaps"), get("radius"), get("accent2")) == ("17", "4", "#ff9ec4"), now
    assert not (n.dir / "home/.local/state/runewm/before-reset").exists()


def test_sound_page(n):
    (n.dir / "bin/wpctl").write_text(f"""#!/bin/sh
echo "wpctl $*" >> {n.dir}/stubs
[ "$1" = status ] && cat {n.dir}/sound
""")
    (n.dir / "sound").write_text("""Audio
 ├─ Sinks:
 │  *   53. Good Speakers        [vol: 0.40]
 │      60. Bad Speakers         [vol: 0.90]
 │  
 ├─ Sources:
 │  *   54. Mic                  [vol: 0.70]
 │  
""")
    asked = lambda: (n.dir / "stubs").read_text().splitlines()
    n.keys("super", "comma")
    press(n, "page Sound")
    n.until(lambda: any("Good Speakers" in r for r in rows(n)), "the speakers")
    assert value(n, "Volume") == "40" and value(n, "Microphone volume") == "70", rows(n)
    mark(n, "Volume"), press(n, "more")
    assert value(n, "Volume") == "45"
    mark(n, "Speakers"), press(n, "field"), press(n, "pick Bad")
    assert value(n, "Speakers") == "Bad Speakers" and value(n, "Volume") == "90", rows(n)
    n.until(lambda: {"wpctl set-volume 53 45%", "wpctl set-default 60"} <= set(asked()), f"wpctl to be asked, got {asked()}")
    assert not any(l.startswith(("speakers", "microphone")) for l in saved(n)), "it isn't a setting of ours"


def test_new_tiles(n):
    for way, beside in {"right": True, "below": False}.items():
        n.msg("do", "set", "new_tiles", way)
        for name in "abc":
            n.app(name)
        n.settle()
        w = by(n.state())
        assert (w["a"].x < w["b"].x < w["c"].x if beside else w["a"].y < w["b"].y < w["c"].y), (way, w)
        for left in (2, 1, 0):
            n.msg("do", "close")
            n.until(lambda: len(n.state()) == left, "it to close")


def test_numbers_and_languages(n):
    n.app("a", "--entry")
    n.msg("key", 79, 1), n.msg("key", 79, 0)
    n.hears("a", "down KP_End")
    n.msg("do", "set", "numlock", "on")
    n.msg("key", 79, 1), n.msg("key", 79, 0)
    n.hears("a", "down KP_1")
    assert "bar-language" not in (n.state() is not None and n.raw)
    n.msg("do", "set", "keyboard", "us,de")
    n.until(lambda: n.state() is not None and "bar-language" in n.raw, "the sign in the bar")
    n.keys("y")
    n.hears("a", "down y")
    n.click(*n.bar("language"))
    w = by(n.state())["a"]
    n.go(*w.middle)
    n.keys("y")
    n.hears("a", "down z")
    # the numbers are still on
    n.msg("key", 80, 1), n.msg("key", 80, 0)
    n.hears("a", "down KP_2")
    n.msg("do", "language", "next"), n.keys("y")
    n.until(lambda: n.heard("a").count("down y") == 2, "the first language again")


def test_a_photo(n):
    photo = n.dir / "home/photo.png"
    subprocess.run(["magick", "-size", "960x540", "gradient:#ff0000-#0000ff", str(photo)], check=True)
    n.msg("do", "set", "wallpaper", str(photo)), n.msg("do", "set", "wallpaper_as", "picture")
    near = lambda at, want: all(abs(a - b) < 12 for a, b in zip(n.pixel(*at), want))
    n.until(lambda: near((900, 60), (242, 0, 13)) and near((900, 1070), (3, 0, 252)), "the photo")
    # letters made of it are something else, and a drawing of ours takes its place
    n.msg("do", "set", "wallpaper_as", "letters")
    n.until(lambda: not near((905, 1062), (3, 0, 252)), "the letters")
    n.msg("do", "set", "wallpaper", "plain")
    n.until(lambda: n.pixel(900, 540) == (0x0b, 0x0e, 0x14), "no picture")


def test_good_night(n):
    slept = lambda: (n.dir / "stubs").exists() and (n.dir / "stubs").read_text().count("systemctl suspend")
    n.msg("do", "set", "suspend_after", "0.03")
    n.until(slept, "it to go to sleep", 6)
    time.sleep(2.5)
    assert slept() == 1, "once is enough"
    n.go(100, 100)
    n.until(lambda: slept() == 2, "it to go to sleep again", 6)


def test_screen_trial(n):
    screen = lambda: (n.state(), n.raw["screen"])[1]
    note = lambda: next((l for l in n.msg("state").splitlines() if "Keep the screen like this?" in l), None)
    n.keys("super", "comma")
    first = screen()
    write(n, "resolution"), n.keys("right")
    n.until(lambda: screen() != first, "another size")
    assert note(), "it has to ask"
    x, y, w, h = map(int, n.raw["menu"][1:])
    assert x >= 0 and y >= 0 and x + w <= int(screen()[0]) and y + h <= int(screen()[1]), "the settings still fit"
    # nobody answers
    n.until(lambda: screen() == first, "the old size to come back", 16)
    assert not note()
    # a yes, with the settings still open over everything
    n.keys("right")
    keep = n.until(note, "the question").split(" ")[5].split(";")
    n.click(*map(int, keep[0].split(",")))
    now = screen()
    n.until(lambda: not note(), "the answer to count")
    time.sleep(.3)
    assert n.menu() and screen() == now


def test_rules(n):
    config(n).write_text(NEW + "rule = title:film float top size 40% 40% at 60% 60%\nrule = title:far workspace 3 stay\nrule = title:big maximize\nrule = title:glass opacity 50\n")
    time.sleep(.2)
    film = n.app("film")
    assert {"floating", "top"} <= film.flags and (film.x, film.y, film.w, film.h) == (115, 33, 77, 21), film
    glass = n.app("glass", "--color", "#ff0000")
    n.settle()
    x, y, wide, tall = glass.content
    r, g, b = n.pixel(x + 50, y + 300)
    assert 90 < r < 200, (r, g, b)
    # it stays over the one that has the keyboard, floating or not
    n.keys("super", "alt", "space")
    n.settle()
    x, y, wide, tall = by(n.state())["film"].content
    n.go(300, 300)
    assert n.pixel(x + 20, y + 20) == (0x40, 0x60, 0x80)
    n.app("far", wait=False)
    far = n.wait_win("^far$")
    assert far.ws == 3 and n.ws == 1, far
    n.app("big")
    assert "maximized" in by(n.state())["big"].flags
    assert n.pixel(x + 20, y + 20) == (0x40, 0x60, 0x80), "top is over a maximized window"
    # and by hand
    n.keys("super", "t")
    assert "top" in next(w for w in n.state() if w.id == n.focus).flags


def test_bar_parts(n):
    n.expected.append("Xwayland terminated")  # it may be told to stop while it is starting
    ticks = n.dir / "home/ticks"
    config(n).write_text(NEW + "module = a 1 echo x >> ticks; wc -l < ticks\nmodule = b 60 echo one; sleep 1; echo two; exec sleep 300\n"
                               "module = c 60 echo bad >&2; exit 3\nmodule_click = a true\nmodule_click = c true\nmodule_click = b echo clicked >> clicks\nbar_right = a b c clock\n")
    n.until(lambda: ticks.exists() and len(ticks.read_text()) > 4, "it to run again")
    width = lambda: (n.state(), [int(n.raw[f"bar-own{i}"][2]) if f"bar-own{i}" in n.raw else 0 for i in range(3)])[1]
    assert width()[0] and width()[1], width()
    assert not width()[2], "nothing said, nothing shown"
    n.click(*n.bar("own1"))
    n.until(lambda: (n.dir / "home/clicks").exists(), "the click")
    asleep = lambda: subprocess.run(["pgrep", "-g", "0", "-f", "sleep 300"], capture_output=True).stdout or [
        p for p in subprocess.run(["pgrep", "-f", "^sleep 300$"], capture_output=True, text=True).stdout.split()
        if str(n.dir) in open(f"/proc/{p}/environ").read()]
    n.until(asleep, "the program that keeps running")
    config(n).write_text(NEW)
    n.until(lambda: not asleep(), "it to stop with its line")
    config(n).write_text(NEW + "module = b 60 exec sleep 300\n")
    n.until(asleep, "it to run again")
    n.msg("quit")
    n.wm.wait(5)
    n.until(lambda: not asleep(), "it to stop with RuneWM")
    n.kids.remove(n.wm)
    from nest import BINARY
    n.wm = n.spawn([str(BINARY), "--headless"])
    time.sleep(.5)


def test_own_looks(n):
    """every window still fits its frame, and clicks land, whatever the frame is made of"""
    art = n.dir / "home/art.txt"
    art.write_text("  /\\_/\\\n ( o.o )\n\t> ^ <\n雪風\n")
    n.app("a"), n.app("b"), n.app("d", "--fixed", "303x207")
    looks = ["frame = own", "frame = own\nframe_text = /~\\|/~\\|\ngaps = 0", "frame = own\nframe_text = ████████\ntitle = off\nbuttons = off",
             "buttons = text\nbutton_text = [_] [+] [x]\nbuttons_side = left", "title_text = {ws}: {app} {title} {nope}", f"wallpaper = {art}\nletters = 01",
             "opacity = 60\nopacity_inactive = 30\ndarken = 50", "notes = bottomleft\ncursor_size = 64"]
    for look in looks:
        config(n).write_text(NEW + look + "\n")
        time.sleep(.15)
        n.until(lambda: all(w.drawn == w.content[2:] or "floating" in w.flags for w in n.state()), f"everyone to fit in {look!r}")
        for name in "abd":
            clicks_land(n, name)
    n.state()
    assert "note4294967295" not in n.raw, n.msg("state")
    # text for buttons can be clicked as well
    config(n).write_text(NEW + "window_mode = free\nbuttons = text\nbutton_text = [_] [+] [x]\n")
    time.sleep(.2)
    a = by(n.state())["a"]
    x, y, wide, _ = a.area
    n.click(x + wide - 35, y + 14)
    n.until(lambda: "a" not in by(n.state()), "the window to close")


def test_messages(n):
    said = lambda: [l for l in n.msg("state").splitlines() if l.startswith("note")]
    send = lambda text, *more: subprocess.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications",
        "--method", "org.freedesktop.Notifications.Notify", "--", "t", "0", "", text, "", "[]", *(more or ["{}"]), "-1"], env=n.env, check=True, capture_output=True)
    for corner, (left, top) in {"topleft": (True, True), "bottomleft": (True, False), "bottomright": (False, False), "topright": (False, True)}.items():
        n.msg("do", "set", "notes", corner), n.msg("do", "set", "notes_time", 1)
        send(corner)
        x, y, w, h = map(int, n.until(lambda: said() and said()[0].split()[3] != "0" and said(), "the card")[0].split()[1:5])
        assert (x < 900, y < 500) == (left, top) and x >= 0 and y >= 0 and x + w <= 1920 and y + h <= 1080, (corner, x, y, w, h)
        n.until(lambda: not said(), "it to go after a second", 3)
    n.msg("do", "quiet")
    assert "quiet = on" in saved(n)
    send("not now")
    time.sleep(.2)
    assert not said()
    send("fire", "{'urgency': <byte 2>}")
    assert "fire" in said()[0]


def test_mouse_settings(n):
    n.app("a"), n.app("b")
    n.settle()
    w = by(n.state())
    n.go(*w["a"].middle), n.settle()
    assert n.focus == w["a"].id
    config(n).write_text(NEW + "follow_mouse = off\ncursor_hide = 0.3\nscroll_speed = 2\nwindow_mode = free\n")
    time.sleep(.2)
    n.go(*w["b"].middle), n.settle()
    assert n.focus == w["a"].id, "the mouse alone changes nothing"
    n.click(*w["b"].middle), n.settle()
    assert n.focus == w["b"].id
    seen = lambda: (n.state(), n.raw["cursor"])[1] == ["true"]
    n.until(lambda: not seen(), "the cursor to hide")
    n.keys("x")
    assert not seen()
    n.go(500, 500)
    assert seen()
    assert "floating" in n.app("c").flags


def test_keyboard_and_programs(n):
    config(n).write_text("start =\nanimations = off\nkeyboard_options = ctrl:swapcaps\nrepeat_delay = 150\nrepeat_rate = 50\nenv = MINE=yes = no\nbind = super+g = run echo $MINE > mine\n")
    time.sleep(.2)
    n.app("a", "--entry")
    n.settle()
    n.msg("key", 58, 1), n.msg("key", 58, 0)
    n.hears("a", "down Control_L")
    n.msg("key", KEYS["x"], 1)
    time.sleep(.6)
    n.msg("key", KEYS["x"], 0)
    text = next(l for l in reversed(n.heard("a")) if l.startswith("text "))[5:]
    assert set(text) == {"x"} and 14 < len(text) < 32, text
    n.keys("super", "g")
    mine = n.dir / "home/mine"
    n.until(lambda: mine.exists() and mine.read_text(), "the program")
    assert mine.read_text() == "yes = no\n"


def test_motion_of_your_own(n):
    n.app("a", "--color", "#ff0000")
    for curve in ["0.68 -0.4 0.3 1.4", "0 0 1 1"]:
        config(n).write_text(f"start =\nsnow = off\nwallpaper = plain\ncurve = {curve}\nopen_time = 200\nclose_time = 0\nmove_time = 150\nswitch_time = 800\nletters = 01\nopen = runes\nswitch = runes\n")
        time.sleep(.15)
        n.app("b", "--color", "#0000ff"), n.settle()
        x, y, wide, tall = by(n.state())["b"].content
        assert n.pixel(x + 100, y + 100) == (0, 0, 255), (curve, n.pixel(x + 100, y + 100))
        n.msg("do", "close"), n.until(lambda: "b" not in by(n.state()), "b to close"), n.settle()
        x, y, wide, tall = by(n.state())["a"].content
        assert n.pixel(x + wide - 100, y + 100) == (255, 0, 0), (curve, n.pixel(x + wide - 100, y + 100))
        n.keys("super", "2")
        time.sleep(.1)
        assert "moving true" in n.msg("state")
        n.keys("super", "1")
        n.still(10)


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.nest = dict(config=NEW)


def test_pages_come_by_themselves(n):
    """A page stayed empty after the click until the mouse moved again."""
    n.keys("super", "comma")
    time.sleep(1)
    x, y, w, h = map(int, n.raw_line("menu")[2:])
    inside = (x + w // 4, y + h // 8, w // 6, h // 2)
    for _ in range(2):
        for page in ("Programs", "Shortcuts", "Bar"):
            at = spot(n, "page " + page)[:2]
            n.click(*at)
            time.sleep(.7)  # nothing is asked in between: that alone would wake it up
            first = n.pixels(*inside)
            time.sleep(.3)
            assert sum(sum(c) > 330 for c in first) > 300 and first == n.pixels(*inside), page


test_pages_come_by_themselves.nest = dict(config="start =\nspeed = 4\nsnow = off\n")


def test_writing_by_hand(n):
    """the caret goes where it is clicked, and text can be marked, copied, cut and pasted"""
    wm = lambda: next(l for l in n.msg("state").splitlines() if l.startswith("menu-row"))
    says = lambda what: next((r.removeprefix(what + " ") for r in rows(n) if r.startswith(what + " ")), None)
    n.keys("super", "comma"), n.until(wm, "the settings")
    press(n, "page Bar")
    mark(n, "Left side")
    x, y, _ = spot(n, "field")
    at = lambda col: (x - 170 + 9 + 10 * col, y)
    # a click in a closed field opens it right there; "apps workspaces title"
    n.click(*at(5))
    assert says("typing") == "apps |workspaces title", rows(n)
    write(n, "power ")
    n.click(*at(0)), time.sleep(.5)
    n.click(*at(13)), n.click(*at(13))
    assert says("marked") == "workspaces", rows(n)
    n.keys("ctrl", "x"), n.keys("backspace"), n.keys("home"), n.keys("ctrl", "v"), write(n, " ")
    assert says("typing") == "workspaces |apps power title", rows(n)
    n.keys("enter")
    assert "bar_left = workspaces apps power title" in saved(n), saved(n)
    n.until(lambda: (n.state(), int(n.raw["bar-workspace0"][0]) < int(n.raw["bar-apps"][0]) < int(n.raw["bar-power"][0]))[1], "the bar in this order")
    # it was on the right before, and there is only one
    assert sum(l.startswith("module-power ") for l in n.msg("state").splitlines()) == 1, n.msg("state")
    # pulled over with the mouse, and with the keys
    n.click(*at(0))
    n.drag(at(0), at(11))
    assert says("marked") == "workspaces ", rows(n)
    n.keys("delete"), n.keys("end"), n.keys("shift", "ctrl", "left"), n.keys("ctrl", "c"), n.keys("ctrl", "a")
    # from an app, and what an app gets
    assert subprocess.run(["wl-paste", "-n"], env=n.env, capture_output=True, text=True).stdout == "title"
    subprocess.run(["wl-copy", "clock nonsense\n"], env=n.env, check=True)
    n.keys("ctrl", "v")
    n.until(lambda: says("typing") == "clock nonsense|", "the text from the app")
    # a word that means nothing is a mistake that can be put right
    n.keys("enter")
    assert says("wrong") and says("typing"), rows(n)
    n.keys("ctrl", "backspace"), n.keys("enter")
    assert "bar_left = clock" in saved(n), (rows(n), saved(n))
    # the search is a field like any other
    n.keys("esc"), n.until(lambda: not n.menu(), "it to close")
    n.keys("super", "comma"), n.until(wm, "the settings")
    write(n, "gap windows")
    found = lambda what: any(what in r for r in rows(n)[1:])
    assert found("Gap between windows"), rows(n)
    sx, sy, _ = spot(n, "search")
    n.click(sx, sy), n.click(sx, sy), n.click(sx, sy)
    write(n, "corners")
    assert found("orner") and not found("Gap between windows"), rows(n)
    n.click(sx, sy), n.keys("home"), n.keys("delete"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    assert subprocess.run(["wl-paste", "-n"], env=n.env, capture_output=True, text=True).stdout == "orners"


test_writing_by_hand.nest = dict(config=NEW + "bar_left = apps workspaces title\n")


def test_one_order_of_the_bar(n):
    """A place that was picked from a list once doesn't undo what is typed later."""
    order = lambda: [l.split()[0][7:] for l in n.msg("state").splitlines() if l.startswith("module-")]
    assert order() == ["power", "apps", "workspaces", "clock", "settings"], order()
    n.keys("super", "comma"), n.until(n.menu, "the settings")
    press(n, "page Bar")
    mark(n, "Right side"), n.keys("enter"), n.keys("home"), write(n, "overview "), n.keys("enter")
    n.until(lambda: order() == ["power", "apps", "workspaces", "clock", "overview", "settings"], "what was typed")
    mark(n, "Left side"), n.keys("enter"), n.keys("home"), n.keys("ctrl", "delete"), n.keys("delete"), n.keys("end"), write(n, " power"), n.keys("enter")
    n.until(lambda: order() == ["apps", "workspaces", "power", "clock", "overview", "settings"], "the other order")
    assert not any(l.startswith("part_") for l in saved(n)), saved(n)
    # and the list still does what it says
    n.msg("do", "set part_power right")
    n.until(lambda: order() == ["apps", "workspaces", "clock", "power", "overview", "settings"], "the button on the other side")
    assert "bar_left = apps workspaces" in saved(n) and not any(l.startswith("part_") for l in saved(n)), saved(n)


test_one_order_of_the_bar.nest = dict(config=NEW + "bar_left = power apps workspaces\nbar_right = settings\npart_power = left\npart_overview = off\n")
