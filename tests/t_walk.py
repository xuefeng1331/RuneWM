"""The bar without a mouse, programs without an entry of their own, and standing still to save power."""
import time

from t_bar import WPCTL, has
from t_overview import NEW, do

PARTS = NEW + "repeat_delay = 1000\nbar_left = apps workspaces windows\nbar_center = clock\nbar_right = volume window_mode notifications power\n"


def on(n):
    """which part of the bar the keys are on"""
    n.state()
    if not (at := n.raw.get("walk")):
        return None
    return next(k[4:] for k, v in n.raw.items() if k.startswith("bar-") and v == at)


def walk(n, *keys):
    for key in keys:
        n.keys(key)
    return on(n)


def test_along_the_bar(n):
    n.app("one"), n.keys("super", "b")
    assert on(n) == "apps"
    assert walk(n, "right") == "workspace0" and walk(n, "right") == "workspace1" and walk(n, "left") == "workspace0"
    assert walk(n, "end") == "power" and walk(n, "right") == "apps" and walk(n, "left") == "power" and walk(n, "home") == "apps"
    assert walk(n, "tab") == "workspace0" and walk(n, "tab") == "workspace1"
    # the tip says what it is without waiting, and none of the keys went to the app
    walk(n, "home"), n.still(), n.state()
    assert "apps" in n.raw_line("tip")[-1].lower() or "app" in " ".join(n.raw_line("tip")).lower(), n.raw_line("tip")
    assert {line for line in n.heard("one") if "down" in line} == {"down Super_L"}
    # Enter goes to a workspace, and the keys go along
    walk(n, "right", "right", "enter")
    assert on(n) is None and n.ws == 2
    n.keys("super", "1"), n.still(), n.keys("a"), n.hears("one", "down a")


def test_menus_and_back(n):
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir)), has(n, "volume")
    n.app("one"), n.keys("super", "b")
    while on(n) != "clock":
        n.keys("right")
    n.keys("enter"), n.still()
    assert n.menu()
    # closed again, it goes on where it was
    n.keys("esc"), n.still()
    assert not n.menu() and on(n) == "clock", (n.menu(), on(n))
    assert walk(n, "right") == "volume", (on(n), n.raw)
    n.keys("up"), n.until(lambda: "set-volume" in calls(n), "the volume")
    n.keys("shift", "enter"), n.until(lambda: "set-mute" in calls(n), "the mute")
    # something that is switched can be switched again
    assert walk(n, "right") == "windowmode"
    n.keys("enter"), n.until(lambda: n.msg("get", "window_mode").strip() == "free", "free windows"), n.still()
    assert on(n) == "windowmode"
    n.keys("enter"), n.until(lambda: n.msg("get", "window_mode").strip() == "tiles", "tiles")
    # whatever is chosen in a menu ends it
    n.keys("home"), n.keys("enter"), n.still()
    assert "Harmless" in str(n.menu())
    n.keys("enter"), n.until(lambda: not n.menu(), "the menu to go")
    assert on(n) is None


def calls(n):
    file = n.dir / "stubs"
    return file.read_text() if file.exists() else ""


def test_other_ways_out(n):
    n.app("one"), n.keys("super", "b"), n.keys("super", "b")
    assert on(n) is None
    # going on with typing, a click, and a window that fills the screen
    n.keys("super", "b"), n.keys("x"), n.hears("one", "down x")
    assert on(n) is None
    n.keys("super", "b"), n.click(900, 600)
    assert on(n) is None
    n.keys("super", "b"), n.keys("super", "2")
    assert on(n) is None and n.ws == 2
    n.keys("super", "1"), n.still(), do(n, "fullscreen"), n.still(), n.keys("super", "b")
    assert on(n) is None
    do(n, "fullscreen"), do(n, "set bar off"), n.still(), n.keys("super", "b")
    assert on(n) is None and n.state()
    # closing the window of a part one is on
    do(n, "set bar top"), n.still(), n.keys("super", "b")
    while not on(n).startswith("window1"):
        n.keys("right")
    n.keys("delete"), n.until(lambda: not n.state(), "the window to close")
    assert on(n) is None or n.state() == []


def test_beside_and_hidden(n):
    do(n, "set bar left"), do(n, "set bar_hide on"), n.go(900, 600), n.still()
    n.keys("super", "b"), n.still()
    assert on(n) == "apps" and walk(n, "down") == "workspace0" and walk(n, "up") == "apps"
    x, y = [int(v) for v in n.raw["bar-apps"][:2]]
    there = n.pixels(0, 0, 60, 400)
    n.keys("esc"), n.still()
    assert on(n) is None and n.pixels(0, 0, 60, 400) != there, "it hides again"


def test_programs(n):
    n.keys("super", "space"), n.still()
    [n.keys(c) for c in "true"], n.still()
    said = [" ".join(map(str, row)) for row in n.menu()]
    assert any("run in a terminal" in line for line in said) and sum("true" in line for line in said) >= 2, said
    for _ in "true":
        n.keys("backspace")
    [n.keys(c) for c in "zzqq"], n.still()
    assert "zzqq" in str(n.menu()) or len(n.menu()) <= 1
    assert "terminal" not in str(n.menu()), n.menu()


def test_save_power(n):
    moving = lambda: len({str(n.pixels(200, 200, 600, 300)) for _ in range(4) if not time.sleep(.15)}) > 1
    assert moving()
    do(n, "set save_power always"), time.sleep(.4)
    assert not moving()
    # a computer without a battery is never on battery
    do(n, "set save_power battery"), time.sleep(.4)
    assert moving()


for test in [test_along_the_bar, test_menus_and_back, test_other_ways_out, test_beside_and_hidden, test_programs]:
    test.nest = dict(config=PARTS)
test_save_power.nest = dict(config=NEW.replace("snow = off", "snow = on"))
