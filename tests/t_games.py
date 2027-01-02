"""X11 apps, games and mouse lock: step 7 of the plan."""

import os
import signal
import subprocess
import time

from nest import LEFT, RIGHT
from t_apps import by, popups, run

GAME = os.path.join(os.path.dirname(__file__), "game.py")


def play(n, title, *flags):
    n.spawn(["/usr/bin/python3", GAME, title, *flags])
    n.until(lambda: any(l.startswith("size") for l in n.heard(title)), title, 15)
    return n.until(lambda: by(n.settle()).get(title), title)


def x11_apps(n, menu_at="300,900"):
    n.use_x11()
    n.app("a")
    n.app("b", "--menu", menu_at)
    return by(n.settle())


def test_x11_windows(n):
    wins = x11_apps(n)
    assert (wins["a"].w, wins["b"].w) == (96, 96), wins
    n.click(500, 500)
    n.hears("a", "pressed 1 490 460")
    n.keys("x")
    n.hears("a", "down x")
    n.go(1500, 500)
    n.keys("y")
    n.hears("b", "down y")
    assert "down y" not in n.heard("a")
    # the menu is a window of its own that places itself
    n.click(1500, 500)
    x, y, w, h = n.until(lambda: popups(n), "the menu")[0]
    assert x >= 970 and y + h <= 1080, (x, y, w, h)
    time.sleep(.2)
    n.click(x + w / 2, y + h - 25)
    n.until(lambda: any(l.startswith("chose") for l in n.heard("b")), "a choice")
    n.until(lambda: not popups(n), "the menu to close")
    n.keys("super", "f")
    n.hears("b", "size 1920 1080")
    n.settle()
    n.keys("super", "f")
    n.hears("b", "size 940 1020")
    n.keys("super", "2")
    n.settle()
    n.keys("super", "1")
    n.settle()
    n.keys("super", "q")
    n.hears("b", "closing")
    n.until(lambda: len(n.settle()) == 1, "b to close")
    # the focus and the keys reach Xwayland on two different ways; a key in the first few ms can overtake
    time.sleep(.1)
    n.keys("z")
    n.hears("a", "down z")


def test_x11_dialog(n):
    n.use_x11()
    n.app("a", "--dialog")
    n.until(lambda: len(n.settle()) == 2, "the dialog")
    assert sum("floating" in w.flags for w in n.state()) == 1, n.state()
    n.app("f", "--fixed", "400x300")
    f = by(n.settle())["f"]
    assert "floating" in f.flags and f.drawn == (400, 300), f


def test_x11_clipboard(n):
    env = dict(n.env)
    n.app("w", "--entry")
    n.use_x11()
    n.app("x", "--entry")
    n.env = env
    n.settle()
    # from X11 to Wayland and back
    n.keys("h"), n.keys("i"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    n.until(lambda: run(n, "wl-paste", "-n").stdout == b"hi", "the copy")
    n.keys("super", "left")
    n.settle()
    n.keys("ctrl", "v")
    n.hears("w", "text hi")
    n.keys("ctrl", "a"), n.keys("y"), n.keys("o"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    n.until(lambda: run(n, "wl-paste", "-n").stdout == b"yo", "the copy")
    n.keys("super", "right")
    n.settle()
    n.keys("ctrl", "a"), n.keys("ctrl", "v")
    n.hears("x", "text yo")


def test_xwayland_crash(n):
    x11_apps(n)
    env = {k: v for k, v in n.env.items() if k not in ("GDK_BACKEND", "DISPLAY")}
    server = subprocess.run(["pgrep", "-P", str(n.wm.pid), "Xwayland"], capture_output=True, text=True).stdout.split()
    assert len(server) == 1, server
    n.expected += ["X11 server closed the connection", "Xwayland terminated"]
    os.kill(int(server[0]), signal.SIGKILL)
    n.until(lambda: not n.state(), "the windows to go")
    n.use_x11()
    n.app("c")
    n.settle()
    n.env = env
    n.app("d")
    n.settle()


CUT_OFF = """
import ctypes, sys
x = ctypes.CDLL("libX11.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
d = ctypes.c_void_p(x.XOpenDisplay(None))
x.XKillClient(d, ctypes.c_ulong(int(sys.argv[1], 16)))
x.XSync(d, 0)
"""


def test_xwayland_cut_off(n):
    """Its last drawings, and a paste that isn't through yet, came for an X11 part that was gone. Found by monkey 1."""
    n.expected += ["X11 server closed the connection", "Xwayland terminated"]
    n.app("w", "--entry")
    n.keys("h"), n.keys("i"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    n.until(lambda: run(n, "wl-paste", "-n").stdout == b"hi", "the copy")
    n.use_x11()
    play(n, "game")
    n.app("x", "--entry")
    n.settle()
    source = n.apps["w"].pid
    os.kill(source, signal.SIGSTOP)
    n.keys("ctrl", "v")
    time.sleep(.3)
    # the server goes on without us, and so do the apps in it
    ours = subprocess.run(["xprop", "-root", "_NET_SUPPORTING_WM_CHECK"], env=n.env, capture_output=True, text=True).stdout.split()[-1]
    # the old server may be gone before this one could say goodbye to it
    subprocess.run(["/usr/bin/python3", "-c", CUT_OFF, ours], env=n.env)
    n.until(lambda: "Xwayland is gone" in n.log.read_text(errors="replace"), "it to notice")
    time.sleep(.3)
    os.kill(source, signal.SIGCONT)
    n.until(lambda: list(by(n.state())) == ["w"], "only the X11 windows to go")
    n.use_x11()
    n.app("y"), n.app("z")
    n.settle()


def mouse_lock(n):
    w = play(n, "game", "lock")
    n.go(*w.middle)
    n.click(*w.middle)
    time.sleep(.3)
    since = len(n.heard("game"))
    for _ in range(20):
        n.msg("move", 150, -90)
        time.sleep(.01)
    moved = lambda: [tuple(map(int, l.split()[1:])) for l in n.heard("game")[since:] if l.startswith("moved")]
    n.until(lambda: sum(m[0] for m in moved()) >= 2900, f"the whole way, got {moved()}")
    assert abs(sum(m[0] for m in moved()) - 3000) < 60 and abs(sum(m[1] for m in moved()) + 1800) < 60, moved()
    # still in the game: a click lands there
    n.msg("button", LEFT, 1), n.msg("button", LEFT, 0)
    n.until(lambda: any(l.startswith("button 1") for l in n.heard("game")[since:]), "the click")
    # shortcuts still get out, and coming back locks again
    n.keys("super", "2")
    n.settle()
    before = len(moved())
    for _ in range(10):
        n.msg("move", 20, 20)
    time.sleep(.2)
    assert len(moved()) == before, moved()
    n.keys("super", "1")
    n.settle()
    n.go(*w.middle)
    time.sleep(.3)
    since = len(n.heard("game"))
    for _ in range(20):
        n.msg("move", 150, 0)
        time.sleep(.01)
    n.until(lambda: sum(m[0] for m in moved()) >= 2900, "the lock to be back")
    # and letting go gives the mouse back
    n.keys("q")
    n.hears("game", "unlock 0")
    time.sleep(.2)
    n.go(*w.middle)
    n.state()
    x, y = n.pointer
    n.msg("move", 30, 40)
    n.state()
    assert n.pointer == (x + 30, y + 40), (n.pointer, x, y)


def test_mouse_lock_wayland(n):
    n.env["SDL_VIDEODRIVER"] = "wayland"
    mouse_lock(n)


def test_mouse_lock_x11(n):
    n.use_x11()
    mouse_lock(n)


def fullscreen_game(n):
    n.app("a")
    w = play(n, "game", "full")
    n.until(lambda: "size 1920 1080" in n.heard("game"), "fullscreen")
    n.until(lambda: n.pixel(3, 3) == (0, 200, 0) and n.pixel(1900, 1070) == (0, 200, 0), "the game on the whole screen")
    n.click(1, 1)
    n.until(lambda: any(l.startswith("button 1 at") for l in n.heard("game")), "a click in the corner")
    n.keys("k")
    n.hears("game", "key 14")
    n.keys("super", "q")
    n.hears("game", "quit")
    n.until(lambda: len(n.settle()) == 1, "it to end")


def test_fullscreen_game_wayland(n):
    n.env["SDL_VIDEODRIVER"] = "wayland"
    fullscreen_game(n)


def test_fullscreen_game_x11(n):
    n.use_x11()
    fullscreen_game(n)


def test_gpu_programs(n):
    n.spawn(["/usr/bin/vkcube", "--wsi", "wayland"])
    n.until(lambda: len(n.settle()) == 1, "vkcube")
    # not es2gears: it waits forever when the driver has already read the message it waits for
    n.spawn(["/usr/bin/mpv", "--no-config", "--no-audio", "--really-quiet", "--loop", "--gpu-context=wayland", "av://lavfi:testsrc2=size=960x540:rate=60"])
    n.until(lambda: len(n.settle()) == 2, "mpv")
    n.use_x11()
    n.spawn(["/usr/bin/vkcube", "--wsi", "xcb"])
    n.until(lambda: len(n.settle()) == 3, "vkcube on X11")
    n.spawn(["/usr/bin/glxgears"])
    n.until(lambda: len(n.settle()) == 4, "glxgears")
    time.sleep(1)
    # they all move
    n.shot(n.dir / "gpu.png")
    spots = [(int((w.x + w.w / 2) * 10), int((w.y + w.h / 2) * 20)) for w in n.state()]
    looks = lambda: [n.pixels(x - 300, y - 200, 600, 400) for x, y in spots]
    one = looks()
    time.sleep(.3)
    two = looks()
    assert all(a != b for a, b in zip(one, two)), [a != b for a, b in zip(one, two)]


test_gpu_programs.needs = ["mpv", "vkcube", "glxgears", "/dev/dri"]


def test_idle(n):
    said = lambda: [l for l in n.log.read_text().splitlines() if l.startswith("idler")]
    n.spawn(["/usr/bin/python3", os.path.join(os.path.dirname(__file__), "copier.py"), "idle"])
    n.until(lambda: said() == ["idler ready", "idler idle"], "idle")
    n.go(500, 500)
    n.until(lambda: said()[-1] == "idler back", "activity")
    n.until(lambda: said()[-1] == "idler idle", "idle again")
    # a playing film keeps it awake, until it is gone
    film = n.spawn(["/usr/bin/mpv", "--no-config", "--no-audio", "--really-quiet", "--loop", "av://lavfi:testsrc2=size=320x240:rate=30"])
    n.until(lambda: n.settle(), "mpv")
    n.go(501, 500)
    n.until(lambda: said()[-1] == "idler back", "activity")
    time.sleep(1)
    assert said()[-1] == "idler back", said()
    film.kill()
    n.until(lambda: said()[-1] == "idler idle", "idle after the film")


def test_wine(n):
    n.use_x11()
    n.env |= dict(WINEDEBUG="-all", WINEDLLOVERRIDES="mscoree,mshtml=")
    n.spawn(["/usr/bin/wine", "notepad"])
    # the first start also shows a "please wait" window
    n.until(lambda: ["Notepad" in w.title for w in n.settle()] == [True], "notepad", 50)
    time.sleep(1)
    n.keys("h"), n.keys("i")
    n.keys("alt", "f")
    n.until(lambda: popups(n), "the File menu")
    n.keys("esc"), n.keys("esc")
    n.until(lambda: not popups(n), "it to close")
    # Wine ignores the request while its menu bar is still active
    time.sleep(.5)
    n.keys("super", "q")
    # it asks whether to save, in a dialog
    n.until(lambda: any("floating" in w.flags for w in n.settle()), "the question")
    time.sleep(.5)
    n.keys("tab"), n.keys("enter")
    n.until(lambda: not n.state(), "notepad to close")


test_wine.needs = ["winegcc"]


HIDE_AND_SEEK = """
import ctypes, sys, time
x = ctypes.CDLL("libX11.so.6")
x.XOpenDisplay.restype = ctypes.c_void_p
d = ctypes.c_void_p(x.XOpenDisplay(None))
root = x.XDefaultRootWindow(d)
w = x.XCreateSimpleWindow(d, ctypes.c_ulong(root), 0, 0, 300, 200, 0, 0, ctypes.c_ulong(0xff0000))
w = ctypes.c_ulong(w)
x.XStoreName(d, w, b"seek")
x.XMapWindow(d, w), x.XSync(d, 0)
for line in sys.stdin:
    if line == "tease\\n":
        # hidden, shown and hidden again before anyone else gets a word in
        x.XGrabServer(d)
        x.XWithdrawWindow(d, w, 0), x.XMapWindow(d, w), x.XWithdrawWindow(d, w, 0)
        x.XUngrabServer(d)
    else:
        x.XMapWindow(d, w)
    x.XSync(d, 0)
"""


def test_x11_hide_and_seek(n):
    """A window that hides again before it was shown went back and forth forever. Found by monkey 1."""
    n.use_x11()
    kid = subprocess.Popen(["/usr/bin/python3", "-c", HIDE_AND_SEEK], env=n.env, stdin=subprocess.PIPE, text=True, cwd=n.dir / "home")
    say = lambda what: (kid.stdin.write(what + "\n"), kid.stdin.flush())
    try:
        for _ in range(3):
            n.wait_win("^seek$")
            say("tease")
            n.until(lambda: not n.win("^seek$"), "it to hide")
            time.sleep(.3)
            busy = lambda: sum(map(int, open(f"/proc/{n.wm.pid}/stat").read().rsplit(")", 1)[1].split()[11:13]))
            before = busy()
            time.sleep(1)
            assert busy() - before < 30, "it goes round and round"
            n.still(2)
            assert not n.win("^seek$")
            say("show")
    finally:
        kid.kill()
        kid.wait()
