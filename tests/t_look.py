"""The look, the motion and the settings. These run as everyone gets it, unlike most others."""

import subprocess
import time

from nest import LEFT

# on a busy computer a key can stay down long enough to repeat
NEW = "start =\nrepeat_delay = 2000\n"


def by(wins):
    return {w.title: w for w in wins}


def config(n):
    return n.dir / "home/.config/runewm/config"


def button(w, i, gaps=8):
    """the middle of a title button, counted from the edge"""
    x, y, wide, _ = w.area
    return x + wide - (gaps // 2 + 14) - 26 * i - 13, y + max(gaps // 2 - 4, 0) + 10


def clicks_land(n, name):
    """a click on the app is where the app thinks it is, right up to its corners"""
    n.still()
    w = n.win(f"^{name}$")
    x, y, wide, tall = (*w.content[:2], *w.drawn)
    for dx, dy in [(0, 0), (wide - 1, 0), (0, tall - 1), (wide - 1, tall - 1), (wide // 2, tall // 2)]:
        # not on the edge of a thin frame, that is for dragging it
        dx, dy = min(max(dx, 6), wide - 7), min(max(dy, 6), tall - 7)
        since = len(n.heard(name))
        n.click(x + dx, y + dy)
        n.hears(name, f"pressed 1 {dx} {dy}", since)


def test_every_look(n):
    n.app("a"), n.app("b"), n.app("d", "--fixed", "303x207")
    looks = ["", "frame = square", "frame = double\ngaps = 0", "frame = retro", "gaps = 40\nborder = 4", "gaps = 0\nborder = 1",
             "title = off\nbuttons = off", "title = center\nbuttons = dots\nbuttons_side = left", "bar = bottom", "bar = off", "bar_style = solid",
             "bar = bottom\nbar_style = slim\ngaps = 24"]
    for look in looks:
        config(n).write_text(NEW + look + "\n")
        time.sleep(.15)
        n.top = 0 if "off" in look and "bar" in look or "bottom" in look else 2
        # the retro frame is made of whole characters, and leaves a rest around windows of a fixed size
        fits = lambda w: w.drawn == w.content[2:] or "retro" in look and "floating" in w.flags
        n.until(lambda: all(map(fits, n.state())), f"everyone to fit in {look!r}")
        w = by(n.state())
        rows = 54 - (0 if look == "bar = off" else 1 if "slim" in look else 2)
        assert w["a"].w * w["a"].h + w["b"].w * w["b"].h == 192 * rows, (look, w)
        for name in "abd":
            clicks_land(n, name)
    assert not n.raw.keys() & {"note4294967295"}


test_every_look.nest = dict(config=NEW)


def test_new_buttons(n):
    n.app("a"), n.app("b"), n.app("c")
    n.settle(), n.still()
    c = n.win("c")
    n.click(*button(c, 1))
    n.settle(), n.still()
    assert "maximized" in n.win("c").flags
    n.click(*button(n.win("c"), 1))
    n.settle(), n.still()
    n.click(*button(n.win("c"), 2))
    n.settle(), n.still()
    assert "minimized" in n.win("c").flags
    n.click(*button(n.win("b"), 0))
    n.until(lambda: not n.win("b"), "b to close")
    n.settle(), n.still()
    n.keys("super", "shift", "m")
    n.settle(), n.still()
    assert {w.title for w in n.state() if "visible" in w.flags} == {"a", "c"}


test_new_buttons.nest = dict(config=NEW + "window_mode = free\n")


def test_settings_menu(n):
    n.app("a", "--color", "#ff0000")
    n.settle(), n.still()
    surface = lambda: n.pixel(24, 8)  # the first pill of the bar
    assert surface() == (0x13, 0x1a, 0x27)
    n.click(*n.bar("settings"))
    n.keys("tab")
    assert n.menu()[0][2] == "Settings" and n.menu()[1][2] == "* Theme yuki", n.menu()
    n.keys("right")
    n.until(lambda: n.menu()[1][2] == "* Theme mocha", "the next theme")
    n.until(lambda: surface() != (0x13, 0x1a, 0x27), "the bar in the new color")
    assert "\ntheme = mocha\n" in config(n).read_text()
    n.keys("left"), n.keys("left")
    assert n.menu()[1][2] == "* Theme paper", n.menu()
    n.keys("esc")
    assert not n.menu()
    n.settle(), n.still()
    text = config(n).read_text()
    assert text.count("theme") == 1 and "theme = paper\n" in text and text.startswith(NEW), text
    clicks_land(n, "a")
    # one that opens a file
    n.keys("super", "comma"), n.keys("shift", "tab"), [n.keys("down") for _ in range(3)], n.keys("enter")
    n.until(lambda: (n.dir / "stubs").exists() and "xdg-open" in (n.dir / "stubs").read_text(), "the file to open")


test_settings_menu.nest = dict(config=NEW)


def test_settings_file(n):
    said = lambda: [l for l in n.msg("state").splitlines() if l.startswith("note")]
    n.app("a")
    n.settle()
    # one mistake is told, the rest counts
    config(n).write_text(NEW + "gaps = many\nbar = bottom\nbind = super+g = run echo g >> ran\nbind = super+q =\n")
    n.until(lambda: said() and "line 3: gaps must be 0 to 40" in said()[0], "the mistake to be told")
    n.until(lambda: n.win("a").area[1] == 0, "the bar to go down")
    n.keys("super", "g")
    n.until(lambda: (n.dir / "home/ran").exists(), "my own shortcut")
    n.keys("super", "q")
    n.hears("a", "down q")
    assert n.win("a")
    # the way editors do it: a new file in place of the old
    new = config(n).with_name("new")
    new.write_text(NEW + "theme = matrix\nkeyboard = de\n")
    new.rename(config(n))
    n.until(lambda: n.win("a").area[1] == 40, "the bar to go up again")
    n.keys("y")
    n.hears("a", "down z")
    # gone for good: nothing changes
    config(n).unlink()
    time.sleep(.3)
    assert n.win("a").area[1] == 40
    config(n).write_text(NEW + "keyboard = klingon\nwallpaper = /no/such.png\n")
    n.until(lambda: said() and ("klingon" in said()[-1] or "such.png" in said()[-1]), "the next mistake")
    n.expected += ["keymap", "xkbcommon"]


test_settings_file.nest = dict(config=NEW)


def test_first_start_writes_the_settings(n):
    n.expected.append("Xwayland terminated")  # it may be told to stop while it is starting
    config(n).unlink()
    n.msg("quit")
    n.wm.wait(5)
    n.kids.remove(n.wm)
    from nest import BINARY
    n.wm = n.spawn([str(BINARY), "--headless"])
    n.until(lambda: config(n).exists(), "a file with the settings")
    text = config(n).read_text()
    assert "#theme = yuki" in text and "#bind = super+enter = terminal" in text
    time.sleep(.5)


test_first_start_writes_the_settings.nest = dict(config=NEW)


def test_motion_ends(n):
    """whatever happens in the middle of an animation, it ends, and the right picture is left"""
    red, blue = (255, 0, 0), (0, 0, 255)
    n.app("a", "--color", "#ff0000")
    n.app("b", "--color", "#0000ff")
    for open_, close, switch in [("runes", "runes", "slide"), ("pop", "pop", "runes"), ("slide", "slide", "fade"), ("fade", "fade", "off"), ("off", "off", "slide")]:
        config(n).write_text(NEW + f"open = {open_}\nclose = {close}\nswitch = {switch}\n")
        time.sleep(.15)
        n.keys("super", "2"), n.keys("super", "3"), n.keys("super", "1")
        n.keys("super", "space"), n.keys("esc"), n.keys("super", "d"), n.keys("super", "d")
        n.settle(), n.still()
        assert n.pixel(300, 500) == red and n.pixel(1300, 500) == blue, open_
        # a third one comes and is killed while it is still coming
        n.app("c", "--color", "#00ff00")
        n.apps["c"].kill()
        n.until(lambda: not n.win("^c$"), "c to go")
        n.app("c", "--color", "#00ff00")
        n.settle(), n.still()
        n.keys("super", "q")
        n.until(lambda: not n.win("^c$"), "c to close")
        n.keys("super", "f"), n.settle(), n.keys("super", "f")
        n.settle(), n.still()
        assert n.pixel(300, 500) == red and n.pixel(1300, 500) == blue, close
        n.keys("super", "m"), n.keys("super", "shift", "m")
        n.settle(), n.still()


test_motion_ends.nest = dict(config=NEW)


def test_gone_leaves_a_picture(n):
    """closing, killing and hiding all leave the window's own picture behind for a moment"""
    config(n).write_text(NEW + "speed = 0.25\nclose = fade\nopen = off\nsnow = off\n")
    time.sleep(.15)
    n.still(20)
    green = lambda: n.pixel(1400, 600)
    for go in ["close", "kill", "hide", "send"]:
        n.app("back", "--color", "#ff0000")
        n.app("c", "--color", "#00ff00")
        n.settle(), n.still(15)
        assert green() == (0, 255, 0), go
        if go == "close":
            n.keys("super", "q")
        elif go == "kill":
            n.apps["c"].kill()
        elif go == "hide":
            n.keys("super", "m")
        else:
            n.keys("super", "alt", "5")
        n.until(lambda: not [w for w in n.state() if w.title == "c" and "visible" in w.flags], "c to go")
        time.sleep(.2)
        r, g, b = green()
        assert g > 90, (go, r, g, b)
        n.still(15)
        assert green()[1] < 60, (go, green())
        for name in ("back", "c"):
            n.apps[name].kill()
        n.until(lambda: not n.state(), "both to go")
        n.still(15)


test_gone_leaves_a_picture.nest = dict(config=NEW)


def test_carrying(n):
    """a dragged window is under the mouse to the pixel, and settles in the cells"""
    n.app("d", "--fixed", "303x207", "--color", "#ff0000")
    n.settle(), n.still()
    d = n.win("d")
    assert "floating" in d.flags and d.content[2:] == (303, 207), d
    x, y = d.area[0] + 90, d.area[1] + 4
    n.go(x, y), n.msg("button", LEFT, 1), n.go(x - 303, y + 157)
    time.sleep(.1)
    left = d.content[0] - 303
    top = d.content[1] + 157
    assert n.pixel(left, top + 50) == (255, 0, 0) and n.pixel(left - 4, top + 50) != (255, 0, 0)
    n.msg("button", LEFT, 0)
    n.still()
    d = n.win("d")
    assert d.content[2:] == (303, 207) and n.pixel(d.content[0], d.content[1] + 50) == (255, 0, 0)
    assert abs(d.content[0] - left) < 10 and abs(d.content[1] - top) < 20
    clicks_land(n, "d")


test_carrying.nest = dict(config=NEW)


def test_wallpapers(n):
    picture = n.dir / "home/red.png"
    subprocess.run(["magick", "-size", "300x100", "xc:#c02020", picture], check=True)
    seen = set()
    for paper in ["mountains", "stars", "runes", "plain", "~/red.png"]:
        config(n).write_text(NEW + f"wallpaper = {paper}\nsnow = off\n")
        time.sleep(.4)
        n.still()
        n.msg("screenshot", n.dir / "whole.ppm")
        # without the bar, where the clock and the numbers change
        seen.add(hash((n.dir / "whole.ppm").read_bytes()[1920 * 3 * 60:]))
    assert len(seen) == 5
    r, g, b = max(n.pixels(600, 300, 60, 60))
    assert r > 100 and g < 90 and b < 90, (r, g, b)


test_wallpapers.nest = dict(config=NEW)


def test_bar_stands_still(n):
    """numbers come and go, but nothing in the bar changes its size or its place"""
    (n.dir / "home/count").write_text("9")
    config(n).write_text(NEW + "animations = off\nclock = %H:%M:%S\nbar_right = cpu ram own volume settings power\nmodule = own 1 cat ~/count\nsnow = off\n")
    n.app("a")
    spots = lambda: {k: v for k, v in n.raw.items() if k.startswith("module-") and "title" not in k}  # noqa: E731
    n.until(lambda: n.state() and len(spots()) == 8, "all parts of the bar")
    # two digits: the only time it gets wider
    (n.dir / "home/count").write_text("10")
    time.sleep(1.5), n.state()
    before, looks, end = spots(), set(), time.time() + 5
    i = 0
    while time.time() < end:
        (n.dir / "home/count").write_text(str([7, 42, 9][i % 3]))
        n.state()
        assert spots() == before, (before, spots())
        n.msg("shown", n.dir / "shot.ppm")
        # the middle of the bar, where the clock is
        data = (n.dir / "shot.ppm").read_bytes()
        looks.add(b"".join(data[-1920 * 1080 * 3:][(y * 1920 + 860) * 3:(y * 1920 + 1060) * 3] for y in range(8, 32)))
        time.sleep(.1)
        i += 1
    assert 5 <= len(looks) <= 7, f"the clock shows seconds, but it changed {len(looks) - 1} times in 5 seconds"
    # the graph is as wide as ever
    assert int(before["module-cpu"][2]) == 22 + 18 + 8 + 50 + 8 + 40, before["module-cpu"]


test_bar_stands_still.nest = dict(config=NEW)
