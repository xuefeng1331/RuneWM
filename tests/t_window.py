"""The settings are a window: they can be dragged, stay on their workspace, and others can be used beside them."""
import time
from nest import KEYS

NEW = "start =\nanimations = off\nrepeat_delay = 2000\n"
LOOK = NEW + "animations = off\nsnow = off\nicons = off\nwallpaper = plain\n"


def own(n):
    """where the settings are, on which workspace, and whether they have the keyboard"""
    line = next((l.split() for l in n.msg("state").splitlines() if l.startswith("settings ")), None)
    return line and dict(rect=tuple(map(int, line[1:5])), ws=int(line[5][3:]), keys=line[6] == "keys=true")


def button(n, name):
    return next((int(x), int(y)) for x, y, says in (l.split(" ", 3)[1:] for l in n.msg("state").splitlines() if l.startswith("button")) if says == name)


def opened(n):
    n.keys("super", "comma")
    n.until(lambda: own(n) and own(n)["keys"], "the settings")
    n.still()


def test_dragged(n):
    opened(n)
    x, y, w, h = own(n)["rect"]
    # held at the line on top of it
    n.drag((x + 200, y + 5), (x + 320, y + 65))
    assert own(n)["rect"] == (x + 120, y + 60, w, h), own(n)
    # never so far that it can't be reached, and not under the bar
    n.drag((x + 320, y + 65), (1900, 5))
    a, b, *_ = own(n)["rect"]
    assert a + w <= 1920 and b >= 40, own(n)
    # Super and the mouse work anywhere on it
    n.msg("key", KEYS["super"], 1)
    n.drag((a + w // 2, b + h // 2), (a + w // 2 - 200, b + h // 2 + 30))
    n.msg("key", KEYS["super"], 0)
    assert own(n)["rect"][:2] == (a - 200, b + 30), own(n)
    # there it is again the next time
    n.click(*button(n, "close"))
    assert own(n) is None
    opened(n)
    assert own(n)["rect"][:2] == (a - 200, b + 30), own(n)
    n.keys("esc")
    assert own(n) is None


def test_beside_apps(n):
    n.app("one"), n.still()
    opened(n)
    x, y, w, h = own(n)["rect"]
    # a click on the app gives it the keyboard, and the settings stay
    n.click(x - 60, y + 200)
    assert own(n) and not own(n)["keys"]
    n.keys("a")
    n.hears("one", "down a")
    # and back
    n.click(x + 250, y + 5)
    assert own(n)["keys"]
    n.keys("b")
    assert "down b" not in n.heard("one") and "Background" in n.menu()[1][2], (n.menu(), n.heard("one"))
    # a menu of the bar takes the keyboard only as long as it is there
    n.keys("super", "space"), time.sleep(.2)
    assert own(n) and not own(n)["keys"]
    n.keys("esc"), time.sleep(.2)
    assert own(n)["keys"]


def test_on_its_workspace(n):
    n.app("one"), n.still()
    opened(n)
    n.keys("super", "2")
    assert own(n) == dict(own(n), ws=1, keys=False)
    n.keys("super", "1")
    assert own(n) == dict(own(n), ws=1, keys=True)
    # taken along, and called from somewhere else
    n.keys("super", "shift", "3"), n.still()
    assert own(n)["ws"] == 3, own(n)
    n.keys("super", "4")
    n.keys("super", "comma"), n.still()
    assert own(n) == dict(own(n), ws=4, keys=True)
    # it closes like a window, and the app is still there
    n.keys("super", "q"), n.still()
    assert own(n) is None and len(n.state()) == 1


def test_lock_and_overview(n):
    opened(n)
    n.keys("super", "o"), n.still()
    assert own(n) and not own(n)["keys"]
    n.keys("esc"), n.still()
    n.until(lambda: own(n)["keys"], "the keyboard to come back")
    n.keys("super", "b"), time.sleep(.1)
    assert not own(n)["keys"]
    n.keys("esc")
    n.until(lambda: own(n)["keys"], "the keyboard to come back from the bar")


for test in test_dragged, test_beside_apps, test_on_its_workspace, test_lock_and_overview:
    test.nest = dict(config=LOOK)
