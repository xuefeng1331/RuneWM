"""Tiling, workspaces, focus, window states: steps 2 and 3 of the plan."""

import os
import random
import signal
import time


def by(wins):
    return {w.title: w for w in wins}


def test_tiles_fill_the_screen(n):
    for t in "abc":
        n.app(t)
    w = by(n.settle())
    assert (w["a"].x, w["a"].w, w["a"].h) == (0, 96, 53), w
    assert w["b"].x == w["c"].x == 96 and w["b"].h + w["c"].h == 53, w
    n.apps["b"].kill()
    n.until(lambda: len(n.state()) == 2, "b to go")
    assert by(n.settle())["c"].h == 53


def test_keys_reach_the_app_and_shortcuts_do_not(n):
    n.app("a")
    n.app("b")
    n.hears("b", "active 1")
    n.keys("q")
    n.hears("b", "down q"), n.hears("b", "up q")
    n.keys("shift", "q")
    n.hears("b", "down Q")
    n.keys("super", "left")
    n.hears("a", "active 1"), n.hears("b", "active 0")
    n.keys("x")
    n.hears("a", "down x"), n.hears("a", "up x")
    assert "down x" not in n.heard("b")
    for t in "ab":
        assert not [l for l in n.heard(t) if "Left" in l], n.heard(t)
    # a key held while the focus moves away is let go in the old app's eyes and not typed in the new one
    n.msg("key", 45, 1)
    n.keys("super", "right")
    n.msg("key", 45, 0)
    n.keys("y")
    n.hears("b", "down y")
    assert "down x" not in n.heard("b"), n.heard("b")


def test_focus_and_swap(n):
    for t in "abc":
        n.app(t)
    w = by(n.settle())
    ids = {w[t].id: t for t in "abc"}

    def focus():
        n.state()
        return ids[n.focus]
    assert focus() == "c"
    for key, want in [("up", "b"), ("left", "a"), ("left", "a"), ("right", "b"), ("down", "c"), ("k", "b"), ("n", "c"), ("h", "a")]:
        n.keys("super", key)
        assert focus() == want, (key, focus(), want)
    n.keys("super", "shift", "right")
    after = by(n.settle())
    assert after["a"].x == 96 and focus() == "a", after
    n.keys("super", "j")
    n.settle()


def test_workspaces(n):
    n.app("a")
    n.app("b")
    n.keys("super", "2")
    assert n.settle() == [] and n.ws == 2 and n.focus == 0
    n.app("c")
    n.keys("super", "tab")
    assert set(by(n.settle())) == {"a", "b"}
    n.keys("super", "shift", "2")  # b goes along
    w = by(n.settle())
    assert n.ws == 2 and set(w) == {"b", "c"} and n.focus == w["b"].id, w
    n.keys("super", "alt", "5")
    assert set(by(n.settle())) == {"c"} and n.ws == 2
    assert n.win("^b$").ws == 5
    n.keys("super", "5")
    assert set(by(n.settle())) == {"b"}
    n.keys("super", "shift", "pageup")
    assert n.ws == 5 and n.settle() and n.ws == 4
    n.keys("super", "0")
    n.settle()
    assert n.ws == 10
    n.keys("super", "0")
    n.keys("super", "shift", "pagedown")  # nothing to move
    n.settle()
    assert n.ws == 10


def test_fullscreen(n):
    n.app("a")
    n.app("b", "--color", "#ff0000")
    before = by(n.settle())["b"]
    n.keys("super", "f")
    w = by(n.settle())
    assert "fullscreen" in w["b"].flags and set(w) == {"b"}, w
    n.hears("b", "fullscreen 1")
    time.sleep(.2)
    n.go(900, 500)
    for x, y in [(1, 1), (1918, 1078), (5, 1070)]:
        assert n.pixel(x, y) == (255, 0, 0), (x, y, n.pixel(x, y))
    # what opens meanwhile stays behind and does not take the keyboard
    n.app("c")
    n.settle()
    assert n.focus == w["b"].id
    n.keys("z")
    n.hears("b", "down z")
    n.keys("super", "f")
    w = by(n.settle())
    assert set(w) == {"a", "b", "c"} and n.focus == w["b"].id, w
    n.hears("b", "fullscreen 0")
    n.keys("super", "f")
    n.apps["b"].kill()
    n.until(lambda: len(n.state()) == 2, "b to go")
    assert set(by(n.settle())) == {"a", "c"}
    assert before.w == 96


def test_maximize_float_centre(n):
    n.app("a")
    n.app("b")
    tile = by(n.settle())["b"]
    n.keys("super", "shift", "f")
    w = by(n.settle())["b"]
    assert (w.x, w.y, w.w, w.h) == (0, 1, 192, 53), w
    n.hears("b", "maximized 1")
    n.keys("super", "shift", "f")
    w = by(n.settle())["b"]
    assert (w.x, w.w) == (tile.x, tile.w), w
    n.keys("super", "alt", "space")
    w = by(n.settle())
    assert "floating" in w["b"].flags and w["a"].w == 192, w
    n.until(lambda: n.win("^b$").drawn == ((w["b"].w - 2) * 10, (w["b"].h - 2) * 20), "b to draw its floating size")
    n.keys("super", "shift", "left")
    moved = by(n.settle())["b"]
    assert moved.x == w["b"].x - 4, moved
    n.keys("super", "c")
    assert by(n.settle())["b"].x == (192 - moved.w) // 2
    n.keys("super", "alt", "space")
    assert "floating" not in by(n.settle())["b"].flags


def test_minimize(n):
    n.app("a")
    n.app("b")
    n.settle()
    n.keys("super", "m")
    w = by(n.settle())
    assert set(w) == {"a"} and w["a"].w == 192 and n.focus == w["a"].id
    n.keys("super", "m")
    assert n.settle() == []
    n.keys("super", "3")
    n.keys("super", "shift", "m")
    assert set(by(n.settle())) == {"a", "b"} and n.ws == 3


def test_close_and_kill(n):
    n.app("a")
    n.app("b")
    n.keys("super", "q")
    n.hears("b", "closing")
    n.until(lambda: len(n.state()) == 1, "b to close")
    # a hung app can't be closed, only killed
    os.kill(n.apps["a"].pid, signal.SIGSTOP)
    n.keys("super", "q")
    time.sleep(.3)
    assert len(n.state()) == 1
    n.keys("super", "shift", "q")
    n.until(lambda: not n.state(), "a to be killed")
    assert n.settle() == []


def test_dialogs_float(n):
    n.app("a")
    n.app("b", "--dialog")
    n.wait_win("b child")
    n.until(lambda: "floating" in n.win("b child").flags, "the dialog to float")
    w = by(n.settle())
    child, parent = w["b child"], w["b"]
    assert n.focus == child.id
    assert abs((child.x + child.w / 2) - (parent.x + parent.w / 2)) <= 1, (child, parent)
    fixed = n.app("f", "--fixed", "333x222")
    assert "floating" in fixed.flags, fixed
    fixed = n.wait_win("^f$", lambda w: w.drawn == (333, 222))
    assert (fixed.w, fixed.h) == (36, 14), fixed
    # the app goes, and its dialog with it
    n.apps["b"].kill()
    n.until(lambda: not n.win("^b"), "both to go")
    n.settle()


RED = (0xc0, 0x40, 0x40)


def on_top(n, title="doc child"):
    """whether the window can be seen where it is"""
    n.still()
    w = n.win(title)
    x, y, wide, tall = w.content
    # near a corner: the arrow may be in the middle
    return "visible" in w.flags and n.pixel(x + wide - 12, y + tall - 12) == RED


def dialog_stays_on_top(n):
    n.app("doc", "--dialog")
    n.wait_win("doc child", lambda w: "floating" in w.flags)
    # over another floating window, wherever the mouse goes
    n.app("other")
    n.msg("do", "float")
    n.settle()
    child, other = n.win("doc child"), n.win("other")
    assert other.x < child.x and other.y < child.y, "it has to be in the way"
    n.click(other.content[0] + 20, other.content[1] + 20)
    n.until(lambda: n.state() and n.focus == other.id, "the other one to get the keyboard")
    assert on_top(n), n.state()
    # over a maximized one
    n.msg("do", "maximize")
    n.settle()
    assert on_top(n), n.state()
    n.msg("do", "maximize")
    # over the window it belongs to, also when that one floats and is clicked
    n.keys("super", "q")
    n.until(lambda: not n.win("other"), "the other one to go")
    doc = n.win("^doc$")
    n.click(doc.content[0] + 20, doc.content[1] + 20)
    n.settle()
    assert on_top(n), n.state()
    n.click(*n.win("doc child").middle)
    # fullscreen is for the window behind it, and the dialog stays in view
    n.keys("super", "f")
    n.until(lambda: "fullscreen" in n.win("^doc$").flags, "fullscreen")
    n.settle()
    assert "fullscreen" not in n.win("doc child").flags and on_top(n), n.state()
    n.keys("super", "f")
    n.until(lambda: "fullscreen" not in n.win("^doc$").flags, "no fullscreen")
    # they go to another workspace and out of sight together
    n.msg("do", "send 3")
    n.until(lambda: {w.ws for w in n.state()} == {3}, "both to move")
    n.keys("super", "3")
    n.settle()
    assert on_top(n)
    n.msg("do", "minimize")
    n.until(lambda: all("minimized" in w.flags for w in n.state()), "both to be gone")
    n.msg("do", "restore")
    n.until(lambda: not any("minimized" in w.flags for w in n.state()), "both to be back")
    n.settle()
    assert on_top(n)


def test_dialog_stays_on_top(n):
    dialog_stays_on_top(n)


def test_dialog_stays_on_top_x11(n):
    n.use_x11()
    dialog_stays_on_top(n)


def test_modal_dialog_keeps_the_keyboard(n):
    n.app("doc", "--dialog")
    n.wait_win("doc child")
    n.settle()
    doc = n.win("^doc$")
    n.go(doc.content[0] + 30, doc.content[1] + 30)
    n.go(doc.content[0] + 60, doc.content[1] + 60)
    assert n.win("doc child").id == (n.state() and n.focus), "the keyboard went to the window that waits"
    n.keys("p")
    n.hears("doc", "child down p")
    # one that isn't in the way lets go of it
    n.apps["doc"].kill()
    n.until(lambda: not n.state(), "both to go")
    n.app("pal", "--dialog", "--loose")
    n.wait_win("pal child")
    n.settle()
    n.click(*n.win("pal child").middle)
    n.go(doc.content[0] + 30, doc.content[1] + 30)
    n.go(doc.content[0] + 60, doc.content[1] + 60)
    n.keys("q")
    n.hears("pal", "down q")


def test_dialog_says_it_late(n):
    n.app("doc", "--dialog", "--late")
    n.wait_win("doc child")
    n.wait_win("doc child", lambda w: "floating" in w.flags)
    n.settle()
    assert on_top(n)


def test_warnings_stay_on_top(n):
    """a warning that belongs to no window, and a game that opens after it"""
    n.app("game", "--fullscreen")
    n.settle()
    n.spawn(["zenity", "--warning", "--text=The disk is almost full"], GDK_BACKEND="wayland")
    warning = n.wait_win("Warning", lambda w: "floating" in w.flags)
    n.settle()
    assert "visible" in n.win("Warning").flags and "fullscreen" in n.win("game").flags
    n.keys("super", "f")
    n.settle()
    assert "fullscreen" not in n.win("Warning").flags, "a warning isn't for the whole screen"
    n.click(30, 30)
    n.keys("super", "f")
    n.until(lambda: "fullscreen" not in n.win("game").flags, "no fullscreen")
    n.app("loose")
    n.msg("do", "float")
    n.settle()
    n.click(*n.win("loose").content[:2])
    n.settle()
    x, y, w, h = n.win("Warning").content
    assert min(n.pixel(x + w - 40, y + 12)) > 200, "it isn't on top any more"


def test_hide_and_come_back(n):
    n.app("a")
    n.app("b", "--blink", "1")
    n.until(lambda: not n.win("^b$"), "b to hide")
    assert by(n.settle())["a"].w == 192
    n.wait_win("^b$")
    assert by(n.settle())["b"].w == 96


def test_app_asks_at_start(n):
    n.app("a")
    n.app("full", "--fullscreen")
    w = by(n.settle())
    assert set(w) == {"full"} and "fullscreen" in w["full"].flags, w
    # it never drew another size first
    assert [l for l in n.heard("full") if l.startswith("size")] == ["size 1920 1080"], n.heard("full")
    n.keys("super", "2")
    n.app("max", "--maximized")
    # a tile doesn't get all of it for asking, only where windows float
    w = by(n.settle())["max"]
    assert "maximized" not in w.flags and w.w == 192
    n.keys("super", "3")
    n.msg("do", "set window_mode free")
    n.app("large", "--maximized")
    w = by(n.settle())["large"]
    assert "maximized" in w.flags and w.w == 192


def test_floating_app_changes_size(n):
    n.app("a", "--fixed", "200x100")
    n.app("b", "--dialog", "--grow", "700x500")
    n.wait_win("b child")
    time.sleep(1.2)
    n.settle()
    w = n.win("b child")
    assert (w.w - 2) * 10 >= w.drawn[0] > (w.w - 3) * 10, w


def test_until_there_is_no_room(n):
    for i in range(14):
        n.app(f"w{i}")
    wins = n.settle()
    assert len(wins) == 14, wins
    for w in wins:
        assert w.w >= 12 and w.h >= 4, w
    n.state()


def test_storm(n):
    """Random commands while apps come and go. Afterwards everything must still make sense."""
    rng = random.Random(5)
    for t in "abcde":
        n.app(t)
    combos = ([("super", k) for k in ["left", "right", "up", "down", "f", "j", "c", "m", "tab", "1", "2", "3"]]
              + [("super", "shift", k) for k in ["left", "right", "up", "down", "f", "m", "1", "2", "pageup", "pagedown"]]
              + [("super", "alt", k) for k in ["space", "2", "3"]])
    for i in range(250):
        n.keys(*rng.choice(combos))
        if rng.random() < .3:
            start, end = [(rng.randrange(1920), rng.randrange(1080)) for _ in range(2)]
            n.drag(start, end, rng.choice([272, 273]))
        if i % 60 == 30:
            n.app(f"x{i}", wait=False)
        if i % 25 == 0:
            n.settle()
    n.settle()
    n.keys("super", "1")
    n.keys("super", "shift", "m")
    n.settle()


def test_strange_titles(n):
    for title in ["漢字とかな" * 30, "tab\there\nnewline \x1b[31m red", "👨‍👩‍👧‍👦 family é ế ﷽", " ", "x" * 5000]:
        n.app("t", "--rename", title, wait=False)
    n.until(lambda: len(n.state()) == 5, "five windows")
    time.sleep(1)
    n.settle()
    # wide characters show up
    w = n.wait_win("^漢字")
    n.go(5, 5)
    data = n.pixels(w.x * 10 + 40, w.y * 20, 40, 20)
    assert max(max(p) for p in data) > 0x70, "the Chinese title is blank"


def test_in_a_window(n):
    """RuneWM in window mode, inside a hidden RuneWM"""
    import re
    import subprocess
    from nest import BINARY, Nest, KEYS
    n.kids.append(n.spawn([str(BINARY)]))
    outer = n.wait_win("^RuneWM$")
    n.settle()
    inner = object.__new__(Nest)
    inner.__dict__.update(n.__dict__, env=n.env | {"WAYLAND_DISPLAY": "wayland-2"}, apps={})
    size = lambda: tuple(map(int, inner.state() and inner.raw["screen"] or inner.raw["screen"]))
    n.until(lambda: size() == n.win("^RuneWM$").content[2:], "the inner screen to fit")
    inner.app("in")
    n.hears("in", "active 1")
    # typing and clicking go through both
    n.go(960, 540)
    n.keys("q")
    n.hears("in", "down q")
    (x, y), (left, top) = outer.content[:2], inner.win("^in$").content[:2]
    n.click(x + 100, y + 200)
    n.hears("in", f"pressed 1 {100 - left} {200 - top}")
    # Alt stands in for Super
    n.keys("alt", "3")
    n.until(lambda: inner.state() and inner.ws == 3, "the inner workspace to change")
    n.keys("alt", "1")
    # it follows its window's size
    n.app("beside")
    n.until(lambda: size() == n.win("^RuneWM$").content[2:] and size()[0] < 1000, "the inner screen to shrink")
    inner.until(lambda: inner.win("^in$").drawn == inner.win("^in$").content[2:] and inner.win("^in$").drawn[0] < 1000, "the inner app to follow", 5)
    n.keys("super", "left")
    n.keys("super", "q")
    n.until(lambda: not n.win("^RuneWM$"), "the window to close")
