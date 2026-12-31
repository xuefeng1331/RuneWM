"""Tiles like Hyprland, or free windows like Windows; and whatever is new can be seen."""

import time

from nest import PLAIN

SHOWN = "start =\nbar_style = pills\nframe = retro\nanimations = on\nspeed = 0.3\n"


def flags(n):
    return {w.title: w.flags for w in n.state()}


def front(n, title):
    """whether the middle of it belongs to it: a click there gives it the keyboard"""
    x, y = n.window(title).middle
    n.click(x, y)
    return focused(n) == title


def focused(n):
    at = int(n.raw_line("focus")[1])
    return next(w.title for w in n.state() if w.id == at)


def test_new_tile_over_a_maximized_one(n):
    n.app("a"), n.app("b")
    n.settle()
    n.msg("do", "maximize")
    assert "maximized" in flags(n)["b"]
    # a new one gets a tile of its own, and everybody makes room
    n.app("c")
    wins = n.settle()
    assert all("maximized" not in f for f in flags(n).values()), flags(n)
    assert len({(w.x, w.y) for w in wins}) == 3, wins
    assert focused(n) == "c"
    # so does one that is only gone to with the keyboard
    n.msg("do", "maximize")
    n.msg("do", "focus left")
    assert "maximized" not in flags(n)["c"], flags(n)


def test_tiles_that_ask_for_all_of_it(n):
    """many programs remember that they were maximized; the next time this may not hide the other windows"""
    n.app("a")
    # both before it is there and afterwards
    n.app("b", "--maximized")
    wins = n.settle()
    assert "maximized" not in str(flags(n)) and len({(w.x, w.w) for w in wins}) == 2, wins
    # what is asked for because of a click is another thing
    n.click(*n.window("b").middle)
    n.msg("do", "focus left")
    c = n.app("c", "--button")
    n.settle()
    n.click(*n.window("c").middle)
    n.until(lambda: "maximized" in flags(n)["c"], "the button of the program to work")
    # it has to be drawn as big as it is, or the click goes beside it
    n.settle(), n.still()
    n.click(*n.window("c").middle)
    n.until(lambda: "maximized" not in flags(n)["c"], "it to go back")
    # and a window that floats covers whatever it wants
    n.msg("do", "set window_mode free")
    n.app("d", "--maximized")
    n.until(lambda: "maximized" in flags(n)["d"], "it to be maximized")


def test_free_windows(n):
    for name in "abcd":
        n.app(name, "--fixed", "500x300")
        time.sleep(.1)
        assert front(n, name), name
    # each lies a bit further than the last, so all of them can be reached
    places = [(w.x, w.y) for w in n.state()]
    assert len(set(places)) == 4, places
    n.msg("do", "maximize")
    n.app("e")
    assert front(n, "e"), "it opened behind the maximized one"


def test_free_dialogs(n):
    """a dialog is over its own window, and not over all the others"""
    n.app("main", "--fixed", "700x400", "--dialog", "--loose")
    n.wait_win("main child")
    n.app("other", "--fixed", "900x600")
    assert front(n, "other")
    n.msg("do", "windows"), n.keys("enter")
    assert focused(n).startswith("main")
    order = [w.title for w in n.state()]
    assert order == ["other", "main", "main child"], order


test_free_dialogs.nest = dict(config=PLAIN + "window_mode = free\n")
test_free_windows.nest = dict(config=PLAIN + "window_mode = free\n")


def test_switch_modes(n):
    for name in "abc":
        n.app(name)
    n.app("dialog", "--fixed", "300x200")
    tiled = {w.title: w.area for w in n.settle() if w.title != "dialog"}
    n.msg("do", "set window_mode free")
    n.until(lambda: all("floating" in f for f in flags(n).values()), "all of them to float")
    # nothing jumps
    assert {w.title: w.area for w in n.state() if w.title != "dialog"} == tiled
    n.msg("do", "focus left"), n.msg("do", "maximize")
    n.msg("do", "set window_mode tiles")
    n.until(lambda: all(("floating" in f) == (t == "dialog") for t, f in flags(n).items()), "the tiles to come back")
    wins = [w for w in n.settle() if w.title != "dialog"]
    assert len({(w.x, w.y) for w in wins}) == 3 and all("maximized" not in w.flags for w in wins), wins


def test_new_window_ends_show_desktop(n):
    n.app("a")
    n.msg("do", "desktop")
    assert not [w for w in n.state() if "visible" in w.flags]
    n.app("b")
    n.until(lambda: all("visible" in f for f in flags(n).values()), "the windows to come back")


def test_flies_into_the_bar(n):
    """dropped on a number in the bar, a window shrinks into it"""
    n.app("a", "--color", "#00ff00"), n.app("b", "--color", "#ff0000")
    n.settle(), n.still()
    n.msg("key", 125, 1)
    n.go(*n.window("b").middle)
    n.msg("button", 272, 1)
    x, y = n.bar("workspace1")
    for i in range(1, 6):
        n.go(1400 + (x - 1400) * i / 5, 500 + (y - 500) * i / 5)
    n.still()
    n.msg("button", 272, 0), n.msg("key", 125, 0)
    assert "moving true" in n.msg("state"), "nothing moves"
    n.until(lambda: n.window("b").ws == 2, "it to be there")
    n.still()
    assert "moving false" in n.msg("state")


test_flies_into_the_bar.nest = dict(config=SHOWN)
