"""What the experts get: shortcuts of every kind, key modes, pockets, events for scripts, and JSON."""

import json
import subprocess
import time

from nest import BINARY, KEYS, LEFT, RIGHT
from t_look import by, config

NEW = "start =\nanimations = off\nrepeat_delay = 300\nrepeat_rate = 20\n"


def wait_file(n, path, what, seconds=6):
    n.until(lambda: path.exists() and what in path.read_text(), f"{what!r} in {path.name}, which has {path.read_text() if path.exists() else None!r}", seconds)


def setup(n, lines):
    config(n).write_text(NEW + lines + "\n")
    n.top = 2
    time.sleep(.2)


def hold(n, *names, down=True):
    for name in names:
        n.msg("key", KEYS[name], int(down))


def sign(n):
    """whether the bar says that a mode is on"""
    n.still()
    return "bar-mode" in n.msg("state")


def test_modes(n):
    setup(n, "bind = super+r = mode size\nbind = [size] l = wider 6\nbind = [size] repeat h = narrower 2\nbind = [size] q = close then mode off")
    n.app("a"), n.app("b", "--entry")
    n.settle()
    n.keys("super", "r")
    assert sign(n) and "\nmode size" in n.msg("state")
    wide = by(n.state())["b"].w
    n.keys("l")
    assert by(n.state())["b"].w == wide + 6
    # held down it goes on
    hold(n, "h")
    n.until(lambda: by(n.state())["b"].w <= wide - 4, "it to get narrower while the key is down")
    hold(n, "h", down=False)
    n.settle()
    now = by(n.state())["b"].w
    time.sleep(.2)
    assert by(n.state())["b"].w == now, "it stopped with the key"
    # other keys still reach the app, the usual shortcuts wait
    n.keys("x")
    n.hears("b", "text x")
    n.keys("super", "q")
    assert "b" in by(n.state())
    n.keys("esc")
    assert not sign(n)
    n.keys("super", "r"), n.keys("q")
    n.until(lambda: "b" not in by(n.state()), "both things of one shortcut")
    assert not sign(n)
    # a click on the sign ends it, and so does taking the mode out of the file
    n.keys("super", "r")
    n.click(*n.bar("mode"))
    assert not sign(n)
    n.keys("super", "r")
    setup(n, "")
    assert not sign(n)
    assert "no mode" in subprocess.run([str(BINARY), "msg", "do", "mode", "nope"], env=n.env, capture_output=True, text=True).stderr


def test_keys_alone_and_let_go(n):
    out = n.dir / "home/out"
    setup(n, "bind = release super = apps\nbind = release super+g = run echo let-go >> ~/out\nbind = super+g = run echo down >> ~/out\nbind = super+b = close then float")
    n.app("a")
    n.keys("super")
    assert "menu Apps" in n.msg("state")
    n.keys("esc")
    # not when it was held for something else
    n.keys("super", "2"), n.keys("super", "1")
    assert "menu Apps" not in n.msg("state")
    x, y = n.win("a").middle
    n.go(x, y), hold(n, "super"), n.msg("button", LEFT, 1), n.msg("button", LEFT, 0), hold(n, "super", down=False)
    assert "menu Apps" not in n.msg("state"), "a click came in between"
    hold(n, "super", "g")
    wait_file(n, out, "down")
    time.sleep(.1)
    assert "let-go" not in out.read_text()
    hold(n, "g", "super", down=False)
    wait_file(n, out, "let-go")


def test_mouse_shortcuts(n):
    setup(n, "bind = mouseback = workspace 3\nbind = super+middleclick = float\nbind = super+scrollup = workspace 5\nbind = alt+click = drag\nbind = super+rightclick =")
    n.app("a", "--entry")
    n.settle()
    x, y = n.win("a").middle
    n.go(x, y)
    # one without anything else held down is taken from the app
    n.msg("button", 0x113, 1), n.msg("button", 0x113, 0)
    n.state()
    assert n.ws == 3
    n.keys("super", "1")
    hold(n, "super"), n.msg("axis", -1), hold(n, "super", down=False), n.state()
    assert n.ws == 5
    n.keys("super", "1")
    hold(n, "super"), n.msg("button", 274, 1), n.msg("button", 274, 0), hold(n, "super", down=False)
    n.still()
    w = n.win("a")
    assert "floating" in w.flags
    # Alt drags now, and Super does so still
    for key in ["leftalt" if "leftalt" in KEYS else "alt", "super"]:
        before = n.win("a")
        n.go(*before.middle)
        hold(n, key), n.msg("button", LEFT, 1)
        n.go(before.middle[0] + 100, before.middle[1] + 60)
        n.msg("button", LEFT, 0), hold(n, key, down=False)
        after = n.win("a")
        assert (after.x - before.x, after.y - before.y) == (10, 3), (key, before, after)
    # taken away: the app gets the click
    since = len(n.heard("a"))
    n.go(*n.win("a").middle)
    hold(n, "super"), n.msg("button", RIGHT, 1)
    n.go(n.win("a").middle[0] + 100, n.win("a").middle[1])
    n.msg("button", RIGHT, 0), hold(n, "super", down=False)
    assert (n.win("a").w, n.win("a").h) == (after.w, after.h)
    # a drag that a key began ends with a click
    n.msg("do", "drag")
    before = n.win("a")
    n.go(before.middle[0] + 200, before.middle[1])
    n.click(before.middle[0] + 200, before.middle[1])
    x = n.win("a").x
    n.go(600, 600)
    assert n.win("a").x == x, "it was let go"


def test_grow(n):
    setup(n, "")
    n.app("a"), n.app("b"), n.app("d", "--fixed", "303x207")
    n.click(*n.win("^a$").middle)
    w = by(n.state())
    n.msg("do", "wider 10")
    n.msg("do", "taller 5")  # nothing above or below: no change
    now = by(n.state())
    assert (now["a"].w, now["b"].w, now["a"].h) == (w["a"].w + 10, w["b"].w - 10, w["a"].h)
    # the one on the right gets wider to the left
    n.click(n.win("^b$").area[0] + 60, 900)
    n.msg("do", "wider 10")
    assert by(n.state())["b"].w == w["b"].w
    n.msg("do", "float"), n.still()
    before = by(n.state())["b"]
    n.msg("do", "narrower 10"), n.msg("do", "shorter 4")
    after = by(n.state())["b"]
    assert (after.w, after.h) == (before.w - 10, before.h - 4) and abs(after.x - before.x - 5) <= 1
    for _ in range(40):
        n.msg("do", "narrower 100"), n.msg("do", "shorter 100")
    small = by(n.state())["b"]
    assert small.w >= 8 and small.h >= 3, small
    for _ in range(3):
        n.msg("do", "wider 100"), n.msg("do", "taller 100")
    n.until(lambda: by(n.state())["b"].area[2] <= 1920, "it to fit")


def test_pocket(n):
    setup(n, f"bind = super+s = pocket term /usr/bin/kitty --config NONE -o confirm_os_window_close=0 --title pocket\nbind = super+a = pocket other sh -c 'sleep 30'\nrule = title:second size 30% 30% at 0 100")
    n.app("a")
    n.settle()
    n.keys("super", "s"), n.keys("super", "s"), n.keys("super", "s")
    w = n.wait_win("^pocket$")
    time.sleep(.5)
    assert len([w for w in n.state() if w.title == "pocket"]) == 1, "once is enough"
    assert "floating" in w.flags and abs(w.w - 134) <= 2, w
    n.keys("super", "s")
    assert "visible" not in n.win("pocket").flags
    # bringing all hidden windows back leaves it where it is, and it comes to wherever it is called
    n.msg("do", "restore")
    assert "visible" not in n.win("pocket").flags
    n.keys("super", "4"), n.keys("super", "s")
    w = n.win("pocket")
    assert "visible" in w.flags and w.ws == 4 and n.focus == w.id
    n.keys("super", "1")
    n.keys("super", "s")
    assert n.win("pocket").ws == 1 and "visible" in n.win("pocket").flags
    n.click(20, 1000) if "a" not in by(n.state()) else n.msg("do", f"show {by(n.state())['a'].id}")
    # it is there, but something else has the keyboard: it comes first
    n.keys("super", "s"), n.state()
    assert n.focus == n.win("pocket").id
    # another program that opens later isn't put into a pocket that nothing came for
    n.keys("super", "a")
    n.app("innocent")
    data = json.loads(n.msg("json"))
    assert {w["title"]: w["pocket"] for w in data["windows"]} == {"a": None, "pocket": "term", "innocent": None}, data
    # gone for good, it starts again
    n.msg("do", f"show {n.win('pocket').id}"), n.msg("do", "close")
    n.until(lambda: not n.win("pocket"), "it to close")
    time.sleep(3)
    n.keys("super", "s")
    n.wait_win("^pocket$")


def test_events(n):
    out = n.dir / "home/out"
    setup(n, 'on = open echo "open $RUNEWM_APP/$RUNEWM_TITLE $RUNEWM_WORKSPACE" >> ~/out\non = workspace echo "now $RUNEWM_WORKSPACE" >> ~/out\n'
             'on = quit echo bye >> ~/out\nbind = super+r = mode x\nbind = [x] a = float')
    heard = open(n.dir / "home/events", "w")
    listener = subprocess.Popen([str(BINARY), "msg", "events"], env=n.env, stdout=heard, start_new_session=True)
    n.kids.append(listener)
    events = lambda: [json.loads(l) for l in (n.dir / "home/events").read_text().splitlines()]  # noqa: E731
    names = lambda: [e["event"] for e in events()]  # noqa: E731
    time.sleep(.3)
    # a title is only text, whatever is in it
    evil = '"$(touch ~/evil)`touch ~/evil`\\'
    n.app("x", "--rename", evil, wait=False)
    n.until(lambda: "title" in names(), "the new title")
    first = next(e for e in events() if e["event"] == "title")
    assert first["window"]["title"] == evil and first["window"]["workspace"] == 1, first
    wait_file(n, out, "open")
    n.keys("super", "3"), n.keys("super", "1"), n.keys("super", "r"), n.keys("a")
    n.until(lambda: "state" in names(), "it to float")
    assert [e["workspace"] for e in events() if e["event"] == "workspace"] == [3, 1]
    assert [e["mode"] for e in events() if e["event"] == "mode"] == ["x"]
    assert next(e for e in events() if e["event"] == "state")["window"]["floating"] is True
    wait_file(n, out, "now 3"), wait_file(n, out, "now 1")
    assert not (n.dir / "home/evil").exists()
    # the same as one big answer
    data = json.loads(n.msg("json"))
    assert data["workspace"] == 1 and data["mode"] == "x" and data["screen"] == {"width": 1920, "height": 1080, "scale": 1}
    (w,) = data["windows"]
    assert w["title"] == evil and w["focused"] and w["visible"] and data["focus"] == w["id"] and w["width"] > 100
    # a listener that stops reading can't hold up anything
    listener.send_signal(19)
    for i in range(300):
        n.msg("do", f"workspace {1 + i % 3}")
    listener.send_signal(18)
    n.settle()
    n.msg("quit")
    wait_file(n, out, "bye")
    n.wm.wait(5)
    listener.wait(5)
    # so that everything is as after any other test
    n.wm.returncode = None
    n.wm.poll = lambda: None
    n.kids.remove(n.wm)


def test_event_storm(n):
    """two commands that keep answering each other don't take the computer down"""
    setup(n, f"on = workspace {BINARY} msg do flip; {BINARY} msg do workspace $((RUNEWM_WORKSPACE % 3 + 1))")
    n.expected = ["too much"]
    n.keys("super", "2")
    time.sleep(2.5)
    running = subprocess.run(["pgrep", "-c", "-f", f"^{BINARY} msg"], capture_output=True, text=True).stdout.strip()
    assert int(running or 0) < 40, running
    setup(n, "")
    n.settle()
    n.app("still-alive")
