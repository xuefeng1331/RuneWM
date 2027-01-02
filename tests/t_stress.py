"""Trying to break it."""

import os
import random
import signal
import socket
import subprocess
import sys
import time
from pathlib import Path

from nest import LEFT, RIGHT, Nest

MANY = """
import gi, sys; gi.require_version("Gtk", "4.0"); from gi.repository import Gtk, GLib
app = Gtk.Application(application_id=None)
def go(app):
    for i in range(int(sys.argv[1])): w = Gtk.ApplicationWindow(application=app, title=f"m{i}", default_width=300, default_height=200); w.set_child(Gtk.Label(label=str(i))); w.present()
app.connect("activate", go); app.run([])
"""


def memory(n):
    """in MB, the WM's own"""
    text = open(f"/proc/{n.wm.pid}/smaps_rollup").read()
    return int(text.split("\nPrivate_Dirty:")[1].split()[0]) / 1024


def files(n):
    return len(os.listdir(f"/proc/{n.wm.pid}/fd"))


def settled(n):
    """how many files are open once everything has started, which goes on for a moment after the first picture"""
    count, since = files(n), time.time()
    while time.time() - since < 1:
        time.sleep(.05)
        if (now := files(n)) != count:
            count, since = now, time.time()
    return count


def quick(n):
    """the WM still answers at once"""
    start = time.time()
    n.msg("state")
    took = time.time() - start
    assert took < .5, f"took {took:.2f} s to answer"


X11_WINDOWS = """
import time
from Xlib import X, display
d = display.Display()
for i in range(30):
    w = d.screen().root.create_window(0, 0, 400, 300, 0, X.CopyFromParent, background_pixel=i * 999, override_redirect=i % 3 == 0)
    w.map(), d.sync(), time.sleep(.03), w.destroy(), d.sync()
"""


def test_x11_windows_leave(_):
    """The picture of every X11 window there ever was stayed in memory: 200 MB after these 90."""
    os.environ["RUNEWM_SOFTWARE"] = "1"  # there the pictures are in memory that can be counted
    with Nest(config="start =\nanimations = off\nsnow = off\n") as n:
        n.expected += ["X11Error"]
        n.use_x11()
        many = lambda: subprocess.run([sys.executable, "-c", X11_WINDOWS], env=n.env | {"HOME": str(Path.home())}, check=True, timeout=30)
        many(), n.settle()
        before = memory(n)
        many(), many(), n.settle()
        assert memory(n) < before + 40, f"{before:.0f} MB, then {memory(n):.0f}"


def test_a_hundred_windows(n):
    kid = n.spawn(["/usr/bin/python3", "-c", MANY, "100"])
    n.until(lambda: len(n.state()) == 100, "100 windows", 40)
    # the app draws them one by one, which takes a while on a busy PC
    n.until(lambda: all(w.drawn == ((w.w - 2) * 10, (w.h - 2) * 20) for w in n.state()), "all of them to be drawn", 40)
    n.settle()
    quick(n)
    for ws in "2 3 4 5".split():
        for _ in range(5):
            n.keys("super", "shift", ws), n.keys("super", "1")
    n.settle()
    n.keys("super", "up"), n.keys("super", "shift", "left"), n.keys("alt", "tab"), n.keys("esc")
    n.settle()
    kid.send_signal(signal.SIGKILL)
    n.until(lambda: not n.state(), "all of them to be gone")
    n.app("after")


def test_hanging_app(n):
    n.app("hung")
    n.app("fine", "--entry")
    hung = n.apps["hung"]
    hung.send_signal(signal.SIGSTOP)
    x, y = n.win("^hung$").middle
    for i in range(2000):
        n.go(x + i % 300, y + i % 200)
    quick(n)
    # resizing, moving and typing go on around it
    n.keys("super", "shift", "right"), n.keys("super", "j"), n.keys("super", "f"), n.keys("super", "f")
    n.go(*n.win("^fine$").middle)
    n.click(*n.win("^fine$").middle)
    n.keys("a")
    n.hears("fine", "down a")
    quick(n)
    # it wakes up again and is still usable
    hung.send_signal(signal.SIGCONT)
    n.settle()
    n.click(*n.win("^hung$").middle)
    n.until(lambda: any(l.startswith("pressed 1") for l in n.heard("hung")), "it to notice the click")
    # asking nicely doesn't work on one that hangs for good
    hung.send_signal(signal.SIGSTOP)
    n.keys("super", "q")
    time.sleep(.3)
    assert n.win("^hung$")
    n.keys("super", "shift", "q")
    n.until(lambda: len(n.state()) == 1, "it to be killed")


def test_garbage(n):
    """Nonsense on the Wayland socket and on ours."""
    run = n.dir / "run"
    paths = [run / n.env["WAYLAND_DISPLAY"], next(run.glob("runewm-*.sock"))]
    before = settled(n)
    rng = random.Random(1)
    for path in paths:
        for i in range(200):
            s = socket.socket(socket.AF_UNIX)
            s.settimeout(1)
            s.connect(str(path))
            try:
                if i % 4:
                    s.sendall(rng.randbytes(rng.choice([1, 7, 8, 100, 5000])))
                if i % 4 == 2:
                    s.sendall(b"\n")
                if i % 4 == 3:
                    s.sendall(b"key " + b"9" * 3000 + b"\n")
            except (BrokenPipeError, ConnectionResetError):
                pass
            s.close()
        quick(n)
    # one that connects and says nothing holds nobody up
    idle = [socket.socket(socket.AF_UNIX) for _ in paths]
    for s, path in zip(idle, paths):
        s.connect(str(path))
    quick(n)
    n.app("a")
    for s in idle:
        s.close()
    n.apps["a"].kill()
    n.until(lambda: not n.state(), "a to go")
    n.until(lambda: files(n) <= before + 8, f"files to be closed, had {before}")


def test_no_leaks(n):
    """Opening, using and closing windows again and again costs nothing in the end."""
    def rounds(count):
        for _ in range(count):
            kid = n.spawn(["/usr/bin/python3", "-c", MANY, "6"])
            n.until(lambda: len(n.state()) == 6, "windows")
            n.keys("super", "f"), n.keys("super", "f"), n.keys("super", "alt", "space")
            n.keys("alt", "tab"), n.keys("esc"), n.keys("super", "space"), n.keys("a"), n.keys("esc")
            n.drag((500, 500), (900, 700))
            kid.kill()
            kid.wait()
            n.until(lambda: not n.state(), "them to go")
        # the last ones are still fading out, and without a graphics card their pictures are in our memory
        n.still()
    rounds(8)
    was, had = memory(n), files(n)
    rounds(24)
    now, has = memory(n), files(n)
    print(f"note: {was:.0f} MB, 24 rounds later {now:.0f} MB; {had} files, then {has}")
    assert now < was + 12 and has <= had + 4, (was, now, had, has)


def test_no_leaks_in_motion(n):
    test_no_leaks(n)


test_no_leaks_in_motion.nest = dict(config="start =\nspeed = 3\n")


def monkey(n, seed, looks=False):
    rng = random.Random(seed)
    n.expected += ["Broken pipe"]
    chords = [("super", k) for k in "f c j m d tab up down left right 1 2 3 4 space".split()]
    chords += [("super", "shift", k) for k in "f m up down left right 1 2 3 pageup pagedown".split()]
    chords += [("super", "alt", k) for k in "space 1 2 3".split()] + [("super", "q"), ("super", "shift", "q"), ("alt", "tab"), ("esc",), ("a",), ("enter",), ("alt", "f4")]
    flags = [[], [], ["--dialog"], ["--fullscreen"], ["--maximized"], ["--menu", "40,40"], ["--fixed", "300x200"], ["--grow", "700x500"], ["--blink", ".3"], ["--entry"]]
    spot = lambda: (rng.randrange(1800), rng.choice([rng.randrange(1080), rng.randrange(60)]))
    kids, end, step = [], time.time() + 35, 0
    config = n.dir / "home/.config/runewm/config"
    before = config.read_text()
    if looks:
        chords += [("super", "comma")] * 3 + [("right",), ("left",), ("down",), ("super", "d"), ("super", "u")] * 2
    pick = {"theme": "yuki mocha nord tokyo gruvbox rose sakura phosphor amber paper", "frame": "round square double retro", "gaps": "0 8 24 40",
            "border": "1 2 4", "bar": "top bottom off", "bar_style": "pills solid slim", "open": "runes pop slide fade off", "close": "runes pop slide fade off",
            "switch": "slide runes fade off", "wallpaper": "mountains stars runes plain /no/such", "title": "left center off", "buttons": "icons dots off",
            "animations": "on on on off", "speed": ".3 1 4"}
    if seed % 2:
        n.use_x11()
    while time.time() < end:
        step += 1
        what = rng.random()
        kids = [k for k in kids if k.poll() is None]
        if what < .12 and len(kids) < 7:
            env = dict(GDK_BACKEND="x11") if seed % 2 and rng.random() < .5 else {}
            kids.append(n.app(f"k{step}", *rng.choice(flags), wait=False, **env))
        elif what < .17 and kids:
            kids.pop(rng.randrange(len(kids))).kill()
        elif what < .20 and kids:
            kid = rng.choice(kids)
            kid.send_signal(signal.SIGSTOP)
            n.keys(*rng.choice(chords))
            kid.send_signal(signal.SIGCONT)
        elif looks and what < .25:
            config.write_text("start =\n" + "".join(f"{k} = {rng.choice(v.split())}\n" for k, v in pick.items() if rng.random() < .5))
        elif what < .55:
            n.keys(*rng.choice(chords))
        elif what < .75:
            n.go(*spot())
            n.click(*spot(), rng.choice([LEFT, RIGHT]))
        elif what < .9:
            chord = rng.random() < .5
            if chord:
                n.msg("key", 125, 1)
            n.drag(spot(), spot(), rng.choice([LEFT, RIGHT]))
            if chord:
                n.msg("key", 125, 0)
        else:
            n.msg("axis", rng.choice([-1, 1])) if rng.random() < .5 else n.go(*spot())
        if step % 25 == 0:
            quick(n)
    # leave whatever menu is open; then everything has to add up again
    n.keys("esc"), n.keys("esc")
    if looks:
        config.write_text("start =\n")
    else:
        # a click in the settings may have changed anything
        config.write_text(before)
    time.sleep(1)
    if looks:
        n.still()
    for ws in "4 3 2 1".split():
        n.keys("super", ws)
        n.settle()
    print(f"note: seed {seed}: {step} things done")


SEED = int(os.environ.get("SEED", 0))


def test_monkey_1(n):
    monkey(n, SEED + 1)


def test_monkey_2(n):
    monkey(n, SEED + 2)


def test_monkey_3(n):
    monkey(n, SEED + 3)


def test_monkey_4(n):
    monkey(n, SEED + 4, looks=True)


def test_monkey_5(n):
    monkey(n, SEED + 5, looks=True)


test_monkey_4.nest = test_monkey_5.nest = dict(config="start =\n")


def test_tile_behind_fullscreen(n):
    """Found by monkey 3: the keyboard was with a window nobody could see."""
    n.app("tile")
    n.keys("super", "2")
    n.app("film")
    n.keys("super", "f")
    n.keys("super", "1")
    n.keys("super", "alt", "2")
    n.keys("super", "2")
    n.settle()
    assert n.focus == n.win("^film$").id
