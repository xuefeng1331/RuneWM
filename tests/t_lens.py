"""The magnifier, the pointer that grows, the letters behind it, and picking a color."""
import time

from nest import LEFT, RIGHT
from t_overview import NEW, do

CLOCK = NEW + "wallpaper = plain\nrepeat_delay = 1000\nwindow_mode = free\n"


def shown(n):
    """what the monitor shows, as a function of the place"""
    ppm = n.dir / "shown.ppm"
    n.msg("shown", ppm)
    head, body = ppm.read_bytes().split(b"\n", 1)
    width = int(head.split()[1])
    return lambda x, y: tuple(body[(int(y) * width + int(x)) * 3:][:3])


def lens(n):
    n.state()
    zoom, grown, picking = n.raw_line("lens")[1:4]
    return float(zoom), float(grown), picking == "picking"


def test_magnifier(n):
    n.app("one", "--color", "#804040"), n.still()
    x, y, w, h = n.window("one").area
    n.go(x + 60, y + 170), n.still()
    assert shown(n)(x + 52, y + 162) == (0x80, 0x40, 0x40), (shown(n)(x + 52, y + 162))
    assert shown(n)(x - 60, y + 170) != (0x80, 0x40, 0x40)
    do(n, "zoom 4"), n.still()
    now = shown(n)
    # what is under the pointer stays there, and everything else goes away from it
    assert lens(n)[0] == 4 and now(x + 52, y + 162) == (0x80, 0x40, 0x40)
    edge = next(i for i in range(0, 60) if n.pixel(x + i, y + 162) == (0x80, 0x40, 0x40))
    assert now(x + 60 - (60 - edge) * 4 + 8, y + 162) == (0x80, 0x40, 0x40)
    assert now(x + 60 - (60 - edge) * 4 - 8, y + 162) != (0x80, 0x40, 0x40)
    # pictures of the screen are as always
    assert n.pixel(x + 52, y + 162) == (0x80, 0x40, 0x40) and n.pixel(x - 60, y + 170) != (0x80, 0x40, 0x40)
    # clicks land on what is seen
    n.click(x + 60, y + 170), n.until(lambda: any("pressed" in line for line in n.heard("one")), "the click")
    # the same again, and it is off
    do(n, "zoom 4"), n.still()
    assert lens(n)[0] == 1
    # steps, also with the wheel, also over a menu, and never too far
    n.keys("super", "equal"), n.keys("super", "equal"), n.still()
    assert abs(lens(n)[0] - 1.25 ** 2) < .02, lens(n)
    n.keys("super", "minus"), n.keys("super", "minus"), n.still()
    assert lens(n)[0] == 1
    n.keys("super", "space"), n.still()
    n.msg("key", 125, 1), n.msg("key", 29, 1)
    for _ in range(40):
        n.msg("axis", "-1")
    n.msg("key", 29, 0), n.msg("key", 125, 0), n.still()
    assert lens(n)[0] == 10 and n.menu(), lens(n)
    n.keys("esc")
    for at in [(0, 0), (1919, 0), (0, 1079), (1919, 1079)]:
        n.go(*at), n.still(), shown(n)(5, 5)
    n.keys("super", "backspace"), n.still()
    assert lens(n)[0] == 1
    for bad in ["zoom", "zoom 0", "zoom 99", "zoom nan", "zoom -3", "pick", "pick x"]:
        assert "ok" not in n.msg("do", *bad.split(), check=False)[:3], bad


def test_smoothly(n):
    do(n, "zoom 5")
    seen = {lens(n)[0] for _ in range(12)}
    n.until(lambda: lens(n)[0] == 5, "it to arrive")
    assert len(seen) > 2, seen
    do(n, "set calm on"), do(n, "zoom 2")
    assert lens(n)[0] == 2


def shake(n, times=14):
    for i in range(times):
        n.go(600 + (i % 2) * 300, 500)


def test_shake(n):
    n.go(600, 500), shake(n), n.still()
    assert lens(n)[1] == 1, "off is off"
    do(n, "set cursor_shake 5"), shake(n)
    n.until(lambda: lens(n)[1] == 5, "the big pointer")
    now = shown(n)
    # far from its tip, where a usual one doesn't reach
    x, y = n.pointer
    n.shot(n.dir / "big.png")
    assert len({now(x + i, y + j) for i in range(30, 60, 4) for j in range(30, 70, 4)}) > 1
    n.until(lambda: lens(n)[1] == 1, "it to be small again")
    # one quick way across the screen is none
    for i in range(12):
        n.go(100 + i * 150, 400)
    assert lens(n)[1] == 1
    # nor is dragging something
    n.app("one"), n.still()
    x, y, w, h = n.window("one").area
    n.go(x + w // 3, y + 12), n.msg("button", LEFT, 1), shake(n), time.sleep(.2)
    assert lens(n)[1] == 1
    n.msg("button", LEFT, 0)


def test_trail(n):
    n.go(100, 500), n.still()
    empty = n.pixel(700, 520)
    do(n, "set cursor_trail ᚠᚢ")
    lit = lambda: sum(p != empty for p in n.pixels(300, 480, 400, 60))
    assert lit() == 0
    for i in range(20):
        n.go(100 + i * 50, 500)
    assert lit() > 60
    n.until(lambda: lit() == 0, "them to fade")
    n.still()
    # not over a film, not when things are calm
    do(n, "set calm on"), [n.go(100 + i * 50, 500) for i in range(20)]
    assert lit() == 0
    do(n, "set calm off"), n.app("film", "--fullscreen"), n.still()
    before = n.pixels(300, 480, 400, 60)
    [n.go(100 + i * 50, 500) for i in range(20)]
    assert n.pixels(300, 480, 400, 60) == before


def test_films_go_on(n):
    """apps draw as often as ever while the screen goes through the magnifier"""
    n.app("one", "--busy"), n.until(lambda: often(n) > 20, "the film")
    do(n, "zoom 3"), time.sleep(1.5)
    assert often(n) > 20, n.heard("one")[-3:]


def often(n):
    said = [line for line in n.heard("one") if line.startswith("frames")]
    return int(said[-1].split()[1]) if said else 0


def test_fine_wheel(n):
    n.app("one"), n.still(), n.go(960, 500)
    n.msg("key", 125, 1), n.msg("key", 29, 1)
    [n.msg("axis", "-0.125") for _ in range(8)]
    n.msg("key", 29, 0), n.msg("key", 125, 0), n.still()
    assert abs(lens(n)[0] - 1.25) < .01, lens(n)
    # and an app gets every part of it, but never those that were for a shortcut
    assert not any("scroll" in line for line in n.heard("one"))
    n.msg("axis", "0.25"), n.hears("one", "scroll 0.25")
    # more than the biggest: the same again still ends it
    do(n, "zoom 15"), n.still()
    assert lens(n)[0] == 10
    do(n, "zoom 15"), n.still()
    assert lens(n)[0] == 1


def test_pick_anywhere(n):
    """the click that picks a color does nothing else"""
    n.app("one", "--color", "#804040"), n.app("two", "--menu", "40,40"), n.still()
    a, b = n.window("one").area, n.window("two").area
    x, y = b[0] + 60, b[1] + 100
    n.click(x, y), n.hears("two", "menu open"), n.still()
    n.keys("super", "shift", "c"), n.click(x + 20, y), n.still()
    assert not lens(n)[2] and not any("chose" in line for line in n.heard("two")), n.heard("two")
    n.keys("esc"), n.hears("two", "menu closed"), n.still()
    was = n.state() and n.focus
    n.keys("super", "shift", "c"), n.click(a[0] + 60, a[1] + 100), n.still()
    assert n.state() and n.focus == was and "#804040" in str(n.raw), (n.focus, was, n.raw)


def test_pick(n):
    n.app("one", "--color", "#804040"), n.app("two", "--color", "#408040"), n.still()
    x, y, w, h = n.window("two").area
    n.keys("super", "shift", "c")
    assert lens(n)[2]
    n.go(x + 60, y + 170), n.still()
    # the wheel makes it easier to hit one pixel
    n.msg("axis", "-1"), n.still()
    assert lens(n)[0] > 1
    n.msg("axis", "1"), n.still()
    n.click(x + 60, y + 170), n.still()
    assert not lens(n)[2]
    assert any("#408040" in line for line in str(n.raw).splitlines()), n.raw
    # the app never got that click
    assert not any("pressed" in line for line in n.heard("two"))
    # taken back
    for stop in (lambda: n.keys("esc"), lambda: n.click(x + 60, y + 170, RIGHT), lambda: n.keys("super", "shift", "c")):
        n.keys("super", "shift", "c")
        assert lens(n)[2]
        stop()
        assert not lens(n)[2]
    do(n, "set pick_as rgb"), n.keys("super", "shift", "c"), n.click(x + 60, y + 170), n.still()
    n.state()
    assert "RuneWM|rgb(64,', '128,', '64)|" in str(n.raw), n.raw


test_pick_anywhere.nest = dict(config=NEW + "wallpaper = plain\nfollow_mouse = off\n")
for test in [test_films_go_on, test_fine_wheel]:
    test.nest = dict(config=NEW)
for test in [test_magnifier, test_pick]:
    test.nest = dict(config=CLOCK)
for test in [test_smoothly, test_shake, test_trail]:
    test.nest = dict(config=CLOCK + "animations = on\nopen = off\nclose = off\n")
