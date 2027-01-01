"""The bar without a mouse, programs without an entry of their own, and standing still to save power."""
import time

from t_bar import ALL, WPCTL, has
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
    n.keys("shift", "tab")
    assert on(n) == "workspace0"
    # the tip says what it is without waiting, and none of the keys went to the app
    walk(n, "home"), n.still(), n.state()
    assert "apps" in n.raw_line("tip")[-1].lower() or "app" in " ".join(n.raw_line("tip")).lower(), n.raw_line("tip")
    assert {line for line in n.heard("one") if "down" in line} == {"down Super_L", "down Shift_L"}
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


def test_keys_and_mouse_at_once(n):
    # the wheel is about what is below the pointer, not about where the ring is
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir)), has(n, "volume")
    with (n.dir / "home/.config/runewm/config").open("a") as file:
        file.write(f"\npart_click = clock down run touch {n.dir}/wrong\n")
    n.until(lambda: "wrong" in n.msg("get", "part_click"), "the click")
    n.keys("super", "b")
    while on(n) != "clock":
        n.keys("right")
    n.go(*n.bar("volume")), n.msg("axis", 1), n.until(lambda: "set-volume" in calls(n), "the volume")
    assert on(n) is None and not (n.dir / "wrong").exists()


def test_a_film_starts(n):
    """The keys are for what is on the screen, not for a bar behind it."""
    do(n, "set bar_wheel workspaces")
    n.app("film", "--fullscreen"), n.until(lambda: n.heard("film") and any("fullscreen 1" in l for l in n.heard("film")), "the film"), n.keys("super", "2"), n.still()
    n.keys("super", "b"), n.keys("up"), n.still()
    assert n.ws == 1
    n.keys("space"), n.hears("film", "down space")
    assert on(n) is None


def test_tray_from_the_keys(n):
    """The app hears where its icon is, for a window beside it."""
    x, y, *_ = [has(n, "tray"), n.raw][1][next(k for k in n.raw if k.startswith("bar-tray"))]
    n.go(900, 700), n.keys("super", "b")
    while not on(n).startswith("tray"):
        n.keys("right")
    n.keys("enter"), n.until(lambda: any("clicked" in a for a in n.asked()), "the click")
    line = next(a for a in n.asked() if "clicked" in a).split()
    assert abs(int(line[-2]) - int(x)) < 60 and int(line[-1]) < 60, line


def test_in_a_terminal(n):
    """It stays open to be read, also after something that makes no sense."""
    term = n.dir / "bin/term"
    term.write_text(f'#!/bin/sh\nshift\nSHELL={n.dir}/bin/shell "$@" >> {n.dir}/said 2>&1\n'), term.chmod(0o755)
    shell = n.dir / "bin/shell"
    shell.write_text("#!/bin/sh\necho it stays\n"), shell.chmod(0o755)
    do(n, "set terminal", str(term))
    said = lambda: (n.dir / "said").read_text() if (n.dir / "said").exists() else ""
    for i, keys in enumerate([[*"echo", "space", *"one", "space", ("shift", "7")], [*"echo", "space", *"two", "space", ("shift", "3"), "x"], [*"echo", "space", *"three", ("shift", "9")]]):
        n.keys("super", "space"), n.keys("shift", "dot")
        for key in keys:
            n.keys(*key) if isinstance(key, tuple) else n.keys(key)
        n.still(), n.keys("down"), n.keys("enter")
        n.until(lambda: said().count("it stays") == i + 1, f"the shell after {keys}, there is {said()}")
    assert "one\n" in said() and "two\n" in said(), said()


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


for test in [test_along_the_bar, test_menus_and_back, test_other_ways_out, test_beside_and_hidden, test_programs, test_keys_and_mouse_at_once, test_a_film_starts, test_in_a_terminal]:
    test.nest = dict(config=PARTS)
test_tray_from_the_keys.nest = dict(config=PARTS.replace("volume", "tray volume"), before=ALL)
test_save_power.nest = dict(config=NEW.replace("snow = off", "snow = on"))
