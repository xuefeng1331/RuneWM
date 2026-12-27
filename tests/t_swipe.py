"""Swipes over a touchpad: workspaces and the overview follow the fingers."""
from t_overview import NEW, closed, do, there

X = lambda n: next((float(l.split()[1]) for l in n.msg("state").splitlines() if l.startswith("camera ")), None)


def swipe(n, dx, dy, steps=10, fingers=3, end="end"):
    n.msg("swipe", "begin", fingers)
    for _ in range(steps):
        n.msg("swipe", "by", dx / steps, dy / steps)
    if end:
        n.msg("swipe", end)


def ws(n):
    n.state()
    return n.ws


def test_workspaces_follow(n):
    n.app("one", "--color", "#c04040"), do(n, "workspace 2"), n.app("two", "--color", "#40c040"), do(n, "workspace 1"), n.still()
    # half way: both can be seen, and the app hears nothing
    swipe(n, -150, 5, end=None)
    assert abs(X(n) - .5) < .02, X(n)
    n.until(lambda: n.pixel(300, 500) == (0xc0, 0x40, 0x40) and n.pixel(1600, 500) == (0x40, 0xc0, 0x40), "both of them")
    n.msg("swipe", "end"), n.still()
    assert ws(n) == 2 and X(n) is None and n.pixel(300, 500) == (0x40, 0xc0, 0x40)
    # not far enough, or cancelled: back it goes
    for how in (dict(dx=-40, dy=0, steps=20), dict(dx=-290, dy=0, end="cancel")):
        swipe(n, **how), n.still()
        assert ws(n) == 2 and X(n) is None, how
    # a quick flick is enough
    swipe(n, 60, 0, steps=3), n.still()
    assert ws(n) == 1
    # there is nothing before the first
    swipe(n, 900, 0, end=None)
    assert -.2 < X(n) < 0
    n.msg("swipe", "end"), n.still()
    assert ws(n) == 1 and X(n) is None
    # a key in the middle of it wins
    swipe(n, -100, 0, end=None), do(n, "workspace 5"), n.msg("swipe", "by", -50, 0), n.msg("swipe", "end"), n.still()
    assert ws(n) == 5 and X(n) is None


def test_overview_follows(n):
    n.app("one", "--color", "#c04040"), n.still()
    swipe(n, 0, -200, end=None)
    assert there(n)[0]
    n.msg("swipe", "end"), n.still()
    assert there(n)[0]
    # a bit down is not enough, more is
    swipe(n, 0, 40, steps=20), n.still()
    assert there(n)[0]
    swipe(n, 0, 200), closed(n)
    swipe(n, 0, -40, steps=20), closed(n)
    # the app has the keyboard again
    n.keys("x"), n.hears("one", "down x")
    # and down shows the desktop
    swipe(n, 0, 200), n.still()
    assert "visible" not in n.window("one").flags
    swipe(n, 0, 200), n.still()
    assert "visible" in n.window("one").flags


def test_others(n):
    n.app("one"), n.still()
    # without the way there it happens at once; four fingers do what one wants
    do(n, "set calm on"), do(n, "set swipe4_up windows"), do(n, "set swipe4_left run touch done")
    swipe(n, -60, 0, end=None)
    assert ws(n) == 1 and X(n) is None
    n.msg("swipe", "by", -60, 0)
    assert ws(n) == 2
    n.msg("swipe", "by", -200, 0), n.msg("swipe", "end")
    assert ws(n) == 2
    swipe(n, 0, -120, fingers=4), n.still()
    assert n.menu()
    n.keys("esc"), n.still()
    # nothing is set for this one, and two fingers are for apps
    swipe(n, 0, 300, fingers=4), swipe(n, -300, 0, fingers=2), n.still()
    assert ws(n) == 2 and there(n) is None
    n.msg("do", "set swipe3_up nonsense", check=False)
    swipe(n, 0, -300), n.still()
    assert there(n)[0]
    # what has begun can end late
    n.msg("swipe", "by", 5, 5), n.msg("swipe", "end")


for test in [test_workspaces_follow, test_overview_follows, test_others]:
    test.nest = dict(config=NEW.replace("speed = 3\n", ""))
