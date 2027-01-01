"""Animations: where things come from, that they can turn back on their way, and that all of them can be drawn."""

import itertools
import time

BASE = "start =\nwallpaper = plain\nsnow = off\nicons = off\nclock = %H:%M\nsignature =\n"


def share(n, x, y, w, h, colour):
    """how much of a part of the screen has this colour"""
    all = n.pixels(x, y, w, h)
    return sum(max(abs(a - b) for a, b in zip(p, colour)) <= 3 for p in all) / len(all)


def drawn(n, x, y, w, h):
    """how much of it isn't the plain wallpaper"""
    return 1 - share(n, x, y, w, h, (0x0b, 0x0e, 0x14))


def place(n):
    """where the open menu is"""
    n.state()
    return tuple(map(int, n.raw["menu"][-4:]))


def halves(n, rect):
    """how much of its left, right, upper and lower part is there"""
    x, y, w, h = rect
    return (drawn(n, x + 4, y + 4, w // 5, h - 8), drawn(n, x + w - w // 5 - 4, y + 4, w // 5, h - 8),
            drawn(n, x + 4, y + 4, w - 8, h // 5), drawn(n, x + 4, y + h - h // 5 - 4, w - 8, h // 5))


def test_menus_come_from_the_bar(n):
    for side, first, last in [("top", 2, 3), ("bottom", 3, 2), ("left", 0, 1), ("right", 1, 0)]:
        n.msg("do", "set", "speed", "10")
        n.msg("do", "set", "bar", side)
        n.still()
        n.click(*n.bar("clock"))
        n.still()
        rect = place(n)
        n.click(*n.bar("clock"))
        n.still()
        n.msg("do", "set", "speed", "0.1")
        n.click(*n.bar("clock"))
        # the front is somewhere in the middle for a good while
        parts = n.until(lambda: next((p for p in [halves(n, rect)] if p[first] > 0.9), None), f"the menu at the {side}")
        assert parts[last] < 0.7, f"{side}: {parts}"
        n.msg("do", "set", "animations", "off")
        n.click(960, 1040 if side != "bottom" else 40)
        n.msg("do", "set", "animations", "on")


test_menus_come_from_the_bar.nest = dict(config=BASE + "menu_open = unroll\nmenu_close = off\n")


def test_windows_come_from_their_place(n):
    n.app("one")
    n.still()
    n.msg("do", "set", "speed", "0.1")
    n.app("two", "--color", "#804040")
    x, y, w, h = n.window("two").area
    red = lambda x: share(n, x, 300, 150, 400, (0x80, 0x40, 0x40))
    parts = n.until(lambda: next((p for p in [(red(x + w - 200), red(x + 20))] if p[0] > 0.9), None), "the window")
    assert x > 900 and parts[1] < 0.5, parts
    n.msg("do", "set", "speed", "10")
    n.still()


test_windows_come_from_their_place.nest = dict(config=BASE + "open = unroll\n")


def test_turns_back_half_way(n):
    n.msg("do", "settings")
    n.still()
    rect = place(n)
    x, y, w, h = rect
    n.msg("do", "settings")
    n.still()
    n.msg("do", "set", "speed", "0.1")
    n.msg("do", "settings")
    light = lambda: sum(map(sum, n.pixels(x + w // 3, y + h // 3, w // 2, 60))) / (w // 2 * 60) - (0x0b + 0x0e + 0x14)
    full = 0x13 + 0x1a + 0x27 - (0x0b + 0x0e + 0x14)
    n.until(lambda: light() > full / 3, "some of the settings")
    before = light()
    n.msg("do", "settings")
    after = light()
    # neither all of it nor nothing
    assert abs(before - after) < full / 6, (before, after, full)
    n.msg("do", "set", "speed", "10")
    n.still()
    assert drawn(n, x, y + h // 3, w, 100) == 0


test_turns_back_half_way.nest = dict(config=BASE + "menu_open = fade\nmenu_close = fade\ncurve = 0 0 1 1\nmenu_from = center\nmenu_time = 600\n")


def test_all_of_them_are_drawn(n):
    n.app("under")
    ways = "auto center edges left right top bottom topleft topright bottomleft bottomright doors curtain pointer random".split()
    effects = "runes unroll glitch pop slide fade off".split()
    patterns = "wave streaks blinds spiral chess scatter".split()
    for way, effect, pattern in itertools.zip_longest(ways, effects * 3, patterns * 4):
        if way is None:
            break
        for key, value in [("open", effect), ("close", effect), ("open_from", way), ("close_to", way), ("menu_from", way), ("notes_from", way), ("runes_pattern", pattern)]:
            n.msg("do", "set", key, value)
        n.app("x")
        n.msg("do", "apps")
        time.sleep(0.05)
        n.msg("do", "apps")
        n.msg("do", "close")
    # and with numbers at their ends
    for key, value in [("runes_trail", 90), ("runes_ragged", 90), ("runes_size", 6), ("runes_shuffle", 0), ("pop_size", 0), ("slide_by", 2000),
                       ("runes_colors", "#ff0000 #00ff00"), ("runes_trail", 5), ("runes_ragged", 0), ("runes_size", 0.5), ("pop_size", 200)]:
        n.msg("do", "set", key, value)
        for effect in ("runes", "pop", "slide"):
            n.msg("do", "set", "menu_open", effect)
            n.msg("do", "apps")
            time.sleep(0.03)
            n.msg("do", "apps")
    n.still()


test_all_of_them_are_drawn.nest = dict(config=BASE + "speed = 3\n")


def test_workspaces_and_calm(n):
    n.app("one")
    for switch in ("slide", "runes", "unroll", "glitch", "fade", "off"):
        n.msg("do", "set", "switch", switch)
        for way in ("across", "down", "auto"):
            n.msg("do", "set", "switch_way", way)
            n.msg("do", "workspace", "2")
            time.sleep(0.04)
            n.msg("do", "workspace", "1")
    n.still()
    # down: the window goes up or down, not to a side
    n.msg("do", "set", "switch", "slide"), n.msg("do", "set", "switch_way", "down"), n.msg("do", "set", "speed", "0.1")
    n.msg("do", "workspace", "2")
    n.until(lambda: drawn(n, 100, 900, 1700, 40) < 0.05, "the window to go up")
    assert drawn(n, 100, 60, 1700, 40) > 0.9
    # calm: nothing moves, so all of it is there or going at the same time
    n.msg("do", "set", "animations", "off"), n.msg("do", "workspace", "1"), n.msg("do", "set", "animations", "on")
    n.msg("do", "set", "calm", "on"), n.msg("do", "set", "switch", "slide")
    n.msg("do", "workspace", "2")
    time.sleep(0.4)
    assert drawn(n, 100, 60, 1700, 40) > 0.9 and drawn(n, 100, 900, 1700, 40) > 0.9
    n.msg("do", "set", "speed", "10")
    n.still()
    assert drawn(n, 100, 60, 1700, 40) == 0


test_workspaces_and_calm.nest = dict(config=BASE)


def test_the_settings_show_it(n):
    from t_settings import mark, press, value
    n.msg("do", "settings")
    n.still()
    press(n, "page Animations")
    n.still()
    mark(n, "Open with")
    n.still()
    x, y, w, h = place(n)
    # a corner, because it grows out of the middle like a window
    look = lambda: share(n, x + 20, y + h - 34, 200, 24, (0x13, 0x1a, 0x27))
    assert look() > 0.6
    n.msg("do", "set", "speed", "0.1")
    press(n, "more")
    # it is gone for a moment and comes again, and nobody has to wait for it
    assert look() < 0.4
    before = value(n, "Open with")
    press(n, "more")
    assert before != value(n, "Open with"), before
    n.msg("do", "set", "speed", "10")
    n.still()
    assert look() > 0.6
    # a notification for the ones of notifications
    mark(n, "Notifications open with")
    press(n, "more")
    n.until(lambda: "A notification" in n.msg("state"), "the example")


test_the_settings_show_it.nest = dict(config=BASE + "repeat_delay = 2000\n")


def test_goodbye(n):
    """logging out isn't sudden, but whoever asks twice doesn't have to wait"""
    n.app("one")
    n.still()
    n.may_end = True
    n.keys("ctrl", "alt", "backspace")
    time.sleep(.25)
    assert n.wm.poll() is None and n.raw_line("moving")[1] == "true"
    n.until(lambda: n.wm.poll() is not None, "it to end", 3)


def test_goodbye_at_once(n):
    n.still()
    n.may_end = True
    n.keys("ctrl", "alt", "backspace")
    began = time.time()
    try:
        n.keys("ctrl", "alt", "backspace")
    except AssertionError:
        pass  # it was gone before the keys were released
    n.until(lambda: n.wm.poll() is not None, "it to end", 2)
    assert time.time() - began < 1.5


test_goodbye.nest = dict(config="start =\nwelcome_time = 800\n")
test_goodbye_at_once.nest = dict(config="start =\nwelcome_time = 3000\n")
