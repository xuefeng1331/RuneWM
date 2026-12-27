"""Dragging windows: where they land, and what pulls at them."""

import time

from nest import LEFT
from t_look import by, config

NEW = "start =\nanimations = off\n"


def title(w):
    x, y, wide, _ = w.area
    return x + wide // 2, y + 10


def lift(n, w, *to):
    """takes a window by its title and carries it, without letting go"""
    n.go(*title(w))
    n.msg("button", LEFT, 1)
    n.go(title(w)[0] + 30, title(w)[1] + 45)
    n.go(*to)
    n.state()
    return tuple(map(int, n.raw["landing"])) if "landing" in n.raw else None


def spot(rect):
    """letters to pixels"""
    x, y, w, h = rect
    return x * 10, y * 20, w * 10, h * 20


def let_go(n):
    n.msg("button", LEFT, 0)
    n.still()
    n.until(lambda: all(w.drawn == w.content[2:] for w in n.state()), "everyone to draw their size")
    return by(n.state())


def rect(w):
    return w.x, w.y, w.w, w.h


def test_tiles_show_where_they_land(n):
    for name in "abc":
        n.app(name)
    n.settle()
    w = by(n.state())
    # next to a window: the half of it that is nearest
    x, y, wide, tall = w["a"].area
    seen = lift(n, w["c"], x + 40, y + tall // 2)
    n.state()
    a = by(n.state())["a"]
    assert seen == spot((0, 2, 48, 52)), seen
    assert rect(a) == (0, 2, 96, 52), "nothing moves before it is let go"
    w = let_go(n)
    assert spot(rect(w["c"])) == seen == w["c"].area and "floating" not in w["c"].flags
    # an edge of the screen: beside everything
    for to, place in [((1919, 500), (96, 2, 96, 52)), ((0, 500), (0, 2, 96, 52)), ((900, 1079), (0, 28, 192, 26)), ((900, 42), (0, 2, 192, 26))]:
        assert lift(n, by(n.state())["b"], *to) == spot(place), (to, place)
        assert rect(let_go(n)["b"]) == place
        n.settle()
    # back in the middle of nothing: a tile again, wherever it is dropped
    assert "landing" not in n.raw


def test_floating_zones(n):
    n.app("a")
    n.msg("do", "float")
    n.still()
    # it may still be drawing itself at the size it had as a tile
    n.until(lambda: all(w.drawn == w.content[2:] for w in n.state()), "it to draw its size")
    before = by(n.state())["a"]
    zones = [((0, 500), (0, 2, 96, 52)), ((1919, 500), (96, 2, 96, 52)), ((0, 42), (0, 2, 96, 26)), ((1919, 1079), (96, 28, 96, 26)), ((900, 1079), (0, 28, 192, 26))]
    for to, place in zones:
        assert lift(n, by(n.state())["a"], *to) == spot(place), to
        assert rect(let_go(n)["a"]) == place
        # away from there it is what it was
        assert lift(n, by(n.state())["a"], 900, 500) is None
        w = let_go(n)["a"]
        assert (w.w, w.h, w.drawn) == (before.w, before.h, before.drawn), (to, w)
    lift(n, by(n.state())["a"], 900, 41)
    assert "maximized" in let_go(n)["a"].flags
    lift(n, by(n.state())["a"], 900, 500)
    w = let_go(n)["a"]
    assert "maximized" not in w.flags and w.drawn == before.drawn


def test_zones_of_your_own(n):
    config(n).write_text(NEW + "snap_left = 0 0 25 100\nsnap_top = off\nsnap_right = 30 10 40 50%\n")
    n.app("a")
    n.msg("do", "float")
    time.sleep(.2)
    assert lift(n, by(n.state())["a"], 0, 500) == spot((0, 2, 48, 52))
    n.go(1919, 500), n.state()
    assert tuple(map(int, n.raw["landing"])) == spot((58, 7, 76, 26)), n.raw["landing"]
    n.go(900, 41), n.state()
    assert "landing" not in n.raw
    let_go(n)
    config(n).write_text(NEW + "snap = off\n")
    time.sleep(.2)
    assert lift(n, by(n.state())["a"], 0, 500) is None
    let_go(n)


def test_magnets(n):
    n.app("a", "--fixed", "303x207"), n.app("b", "--fixed", "403x307")
    # out of the way of the other one
    lift(n, by(n.state())["b"], 1400, 700), let_go(n)
    a = by(n.state())["a"]
    grip = title(a)[0] - a.x * 10, title(a)[1] - a.y * 20
    put = lambda x, y: (x + grip[0], y + grip[1])
    # near the edges of the screen it goes to them, a bit further away it doesn't
    lift(n, a, *put(13, 54)), let_go(n)
    a = by(n.state())["a"]
    assert (a.x, a.y) == (0, 2), a
    lift(n, a, *put(40, 140)), let_go(n)
    a = by(n.state())["a"]
    assert (a.x, a.y) == (4, 7), a
    # and to other windows
    b = by(n.state())["b"]
    lift(n, a, *put((b.x + b.w) * 10 + 14, b.y * 20 - 13)), let_go(n)
    a = by(n.state())["a"]
    assert (a.x, a.y) == (b.x + b.w, b.y), (a, b)
    config(n).write_text(NEW + "snap_distance = 0\n")
    time.sleep(.2)
    assert rect(by(n.state())["a"]) == rect(a), "a new setting moves nothing, even over the edge"
    lift(n, a, *put(10, 60)), let_go(n)
    a = by(n.state())["a"]
    assert (a.x, a.y) == (1, 3), a


def test_snap_keys(n):
    n.app("a"), n.app("b")
    n.settle()
    n.keys("super", "ctrl", "alt", "down")
    n.settle()
    assert rect(by(n.state())["b"]) == (0, 28, 192, 26)
    n.msg("do", "float")
    before = by(n.state())["b"]
    n.keys("super", "ctrl", "alt", "left")
    assert rect(by(n.state())["b"]) == (0, 2, 96, 52)
    n.keys("super", "ctrl", "alt", "right")
    assert rect(by(n.state())["b"]) == (96, 2, 96, 52)
    n.keys("super", "ctrl", "alt", "right")
    assert rect(by(n.state())["b"]) == rect(before), "a second time takes it back"
    n.msg("do", "snap", "topright")
    assert rect(by(n.state())["b"]) == (96, 2, 96, 26)
    n.msg("do", "snap", "top")
    assert "maximized" in by(n.state())["b"].flags
    n.msg("do", "snap", "top")
    assert "maximized" not in by(n.state())["b"].flags


def test_double_click_on_title(n):
    n.app("a"), n.app("b"), n.app("d", "--fixed", "303x207")
    n.settle()
    for name, does in (("a", True), ("d", False)):
        spot = title(by(n.state())[name])
        n.click(*spot), n.click(*spot)
        assert ("maximized" in by(n.state())[name].flags) == does, name
    a = by(n.state())["a"]
    n.click(*title(a))
    time.sleep(.5)
    n.click(*title(a))
    assert "maximized" in by(n.state())["a"].flags, "two slow clicks are two clicks"
    time.sleep(.5)
    n.click(*title(a)), n.click(*title(a))
    assert "maximized" not in by(n.state())["a"].flags


def test_dropping_on_a_workspace(n):
    n.app("a"), n.app("b")
    n.msg("do", "float")
    n.still()
    before = by(n.state())["b"]
    assert lift(n, before, *n.bar("workspace2")) is None
    w = let_go(n)["b"]
    assert w.ws == 3 and "floating" in w.flags
    n.keys("super", "3")
    n.still()
    assert rect(by(n.state())["b"]) == rect(before), "it is where it was"


def test_window_closes_in_the_air(n):
    n.app("a"), n.app("b")
    lift(n, by(n.state())["b"], 0, 500)
    n.apps["b"].terminate()
    n.until(lambda: "b" not in by(n.state()), "b to go")
    assert "landing" not in n.raw
    n.msg("button", LEFT, 0)
    n.settle()


for test in (test_tiles_show_where_they_land, test_floating_zones, test_zones_of_your_own, test_magnets, test_snap_keys, test_double_click_on_title,
             test_dropping_on_a_workspace, test_window_closes_in_the_air):
    test.nest = dict(config=NEW)
