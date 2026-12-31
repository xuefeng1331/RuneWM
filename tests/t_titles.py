"""Clicks on titles, the menu of a window, and floating windows that remember their place."""
import os
import time

from nest import LEFT, MIDDLE, RIGHT
from t_overview import NEW, do

FREE = NEW + "window_mode = free\nfollow_mouse = off\nrepeat_delay = 1000\n"


def title(n, name):
    """a place on the title, away from its buttons"""
    w = n.window(name)
    x, y, wide, _ = w.area
    return x + wide // 3, y + 12


def flags(n, name):
    return n.window(name).flags


def choose(n, text):
    n.until(lambda: any(text in t for _, _, t in n.menu()), f"{text!r} in {n.menu()}")
    n.still()
    x, y = next((x, y) for x, y, t in n.menu() if text in t)
    n.click(x, y), n.still()


def test_window_menu(n):
    n.app("one", "--color", "#804040"), n.app("two", "--color", "#408040"), n.still()
    # of the one behind; it comes to the front
    n.click(*title(n, "one"), RIGHT), n.still()
    assert n.menu() and any("Close" in t for _, _, t in n.menu()), n.menu()
    choose(n, "Always on top")
    assert "top" in flags(n, "one"), flags(n, "one")
    n.click(*title(n, "one"), RIGHT), choose(n, "As big as possible")
    assert "maximized" in flags(n, "one")
    n.click(*title(n, "one"), RIGHT), choose(n, "Smaller again")
    assert "maximized" not in flags(n, "one")
    # to another workspace, without going there
    n.click(*title(n, "one"), RIGHT), choose(n, "To another workspace"), choose(n, "Workspace 3")
    assert n.state() and n.ws == 1 and n.window("one").ws == 3
    # hidden, and back
    n.click(*title(n, "two"), RIGHT), choose(n, "Hide")
    assert "minimized" in flags(n, "two")
    n.keys("super", "shift", "m"), n.still()
    # it can be seen through, and the menu stays open for that
    n.click(*title(n, "two"), RIGHT), n.still()
    row = next(i for i, (_, _, t) in enumerate(n.menu()) if "Opacity" in t)
    for _ in range(row - 1):
        n.keys("down")
    for _ in range(4):
        n.keys("left")
    n.still()
    assert any("80" in t for _, _, t in n.menu() if "Opacity" in t), n.menu()
    # nothing is lost by one wrong click
    n.keys("esc"), n.click(*title(n, "two"), RIGHT), choose(n, "Force it")
    assert "saved" in n.menu()[0][2] and len(n.state()) == 2, n.menu()
    choose(n, "Leave it open")
    assert any("Hide" in t for _, _, t in n.menu())
    # the window dies under its menu
    do(n, "close"), n.until(lambda: not n.menu(), "the menu to go with its window")
    assert [w.title for w in n.state()] == ["one"]
    n.keys("super", "3"), n.still(), n.click(*title(n, "one"), RIGHT), choose(n, "Force it"), choose(n, "Force it")
    n.until(lambda: not n.state(), "it to be gone")


def test_title_clicks(n):
    n.app("one", "--color", "#804040"), n.app("two", "--color", "#408040"), n.still()
    twice = lambda name: (n.click(*title(n, name)), n.click(*title(n, name)), n.still())
    twice("one")
    assert "maximized" in flags(n, "one")
    twice("one")
    assert "maximized" not in flags(n, "one")
    do(n, "set title_double top"), time.sleep(.5), twice("one")
    assert "top" in flags(n, "one"), flags(n, "one")
    do(n, "set title_double nothing"), time.sleep(.5)
    before = n.window("one").area
    twice("one")
    assert n.window("one").area == before and "top" in flags(n, "one")
    do(n, "set title_middle minimize"), n.click(*title(n, "one"), MIDDLE), n.still()
    assert "minimized" in flags(n, "one")
    do(n, "set title_right nothing"), n.click(*title(n, "two"), RIGHT), n.still()
    assert not n.menu()
    # the wheel: along the workspaces, and not over the end of them
    do(n, "set title_wheel workspace")
    n.go(*title(n, "two")), n.msg("axis", "1"), n.still()
    assert n.window("two").ws == 2 and n.state() and n.ws == 2, n.state()
    n.go(*title(n, "two")), n.msg("axis", "-1"), n.still(), n.go(*title(n, "two")), n.msg("axis", "-1"), n.still()
    assert n.window("two").ws == 1
    do(n, "set title_wheel opacity"), n.go(*title(n, "two"))
    solid = n.pixel(*[v + d for v, d in zip(n.window("two").area[:2], (60, 80))])
    for _ in range(30):
        n.msg("axis", "1")
    n.still()
    assert n.pixel(*[v + d for v, d in zip(n.window("two").area[:2], (60, 80))]) != solid


def test_wheel_on_titles(n):
    n.app("one", "--color", "#804040"), n.app("two", "--color", "#408040"), n.still()
    # shortcuts with the wheel count there, too
    n.go(*title(n, "two")), n.msg("key", 125, 1), n.msg("axis", "1"), n.msg("key", 125, 0), n.still()
    assert n.state() and n.ws == 2, n.ws
    n.keys("super", "1"), n.still()
    # a step starts where the settings are
    do(n, "set opacity 60"), do(n, "set opacity_inactive 60"), do(n, "set title_wheel opacity"), time.sleep(.5), n.still()
    x, y = [v + d for v, d in zip(n.window("two").area[:2], (60, 80))]
    green = n.pixel(x, y)[1]
    n.go(*title(n, "two")), n.msg("axis", "1"), n.still()
    assert n.pixel(x, y)[1] < green < 0x80, (n.pixel(x, y), green)
    # parts of a notch add up to one workspace
    do(n, "set title_wheel workspace"), time.sleep(.3)
    [n.msg("axis", "0.125") for _ in range(8)]
    n.still()
    assert n.window("two").ws == 2


def test_small_and_far(n):
    """a window smaller than its app wants comes back where it was"""
    n.app("one", "--size", "1500x300"), n.still()
    do(n, "narrower 90"), n.still()
    x, y = title(n, "one")
    n.drag((x, y), (x + 600, y + 100)), n.still()
    was = n.window("one").area
    assert was[0] > 420 and was[2] < 900 and was[0] + was[2] < 1920, was
    do(n, "close"), n.until(lambda: not n.state(), "it to go")
    n.app("one", "--size", "1500x300"), n.still()
    assert n.window("one").area == was, (n.window("one").area, was)


def test_places(n):
    n.app("one", "--color", "#804040"), n.still()
    first = n.window("one").area
    n.drag(title(n, "one"), (title(n, "one")[0] - 300, title(n, "one")[1] - 200)), n.still()
    do(n, "wider 10"), do(n, "taller 4"), n.still()
    moved = n.window("one").area
    assert moved != first
    do(n, "close"), n.until(lambda: not n.state(), "it to go")
    n.app("again", "--color", "#804040"), n.still()
    assert n.window("again").area == moved, (n.window("again").area, moved)
    # a second one of the same app isn't exactly over the first
    n.app("third", "--color", "#408040"), n.still()
    assert n.window("third").area[:2] != moved[:2]
    # a dialog stays with its window, and maximized ones come back maximized
    do(n, "close"), time.sleep(.3), do(n, "maximize"), n.still(), do(n, "close"), n.until(lambda: not n.state(), "all to go")
    n.app("big", "--color", "#408040"), n.still()
    assert "maximized" in flags(n, "big")
    do(n, "maximize"), n.still()
    assert n.window("big").area[2:] == moved[2:], n.window("big").area
    kept = next(n.dir.rglob("runewm/places"))
    assert len(kept.read_text().splitlines()) == 1
    # whatever is in the file
    do(n, "set float_remember off"), do(n, "close"), n.until(lambda: not n.state(), "it to go")
    n.app("new", "--color", "#408040"), n.still()
    assert n.window("new").area == first, (n.window("new").area, first)


def test_where_it_opens(n):
    do(n, "set float_place mouse"), n.go(400, 300)
    n.app("one", "--color", "#804040"), n.still()
    x, y, w, h = n.window("one").area
    assert x <= 400 <= x + w and y <= 300 <= y + h and x >= 0 and y >= 0, (x, y, w, h)
    do(n, "set float_place room")
    n.app("two", "--color", "#408040"), n.still()
    a, b = n.window("one").area, n.window("two").area
    assert a[0] + a[2] <= b[0] or b[0] + b[2] <= a[0] or a[1] + a[3] <= b[1] or b[1] + b[3] <= a[1], (a, b)


def test_buttons_of_your_own(n):
    """only close, on the left, and unseen until the mouse is on the title"""
    n.app("one", "--color", "#804040"), n.app("two", "--color", "#408040"), n.still()
    x, y, w, _ = n.window("two").area
    # the close button is where the first one from the left would be
    at = (x + 34, y + 12)
    # its cross, and the plate behind it
    look = lambda: n.pixels(x + 22, y + 4, 24, 16)
    n.go(x + w // 2, y + 200), n.still()
    hidden = look()
    n.go(x + w // 2, y + 12), n.still()
    assert look() != hidden, "nothing to see with the mouse on the title"
    do(n, "set buttons_when always"), n.go(x + w // 2, y + 200), time.sleep(.3), n.still()
    assert look() != hidden, "always isn't always"
    do(n, "set buttons_when pointer"), time.sleep(.3), n.still()
    # one that can't be seen can still be clicked
    n.click(*at), n.until(lambda: len(n.state()) == 1, "two to go")
    # what doesn't name a button changes nothing
    do(n, "set buttons_shown close closed"), time.sleep(.3)
    assert n.msg("get", "buttons_shown").strip() == "close", n.msg("get", "buttons_shown")


test_buttons_of_your_own.nest = dict(config=FREE + "buttons_side = left\nbuttons_shown = close\nbuttons_when = pointer\n")
test_small_and_far.nest = dict(config=FREE + "float_remember = on\n")
for test in [test_window_menu, test_title_clicks, test_where_it_opens, test_wheel_on_titles]:
    test.nest = dict(config=FREE)
test_places.nest = dict(config=FREE + "float_remember = on\n")
