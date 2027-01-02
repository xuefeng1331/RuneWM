"""Windows that need the user: apps that stop answering, and apps that call."""

import json
import random
import signal
import struct
import time

from fuzz import Client, text
from t_boxes import door
from t_paper import put

ALERT = (0xff, 0x9a, 0x76)

X11_CALLER = """
import os, sys, time
from Xlib import X, Xutil, display
from Xlib.protocol import event
d = display.Display(); s = d.screen(); A = d.intern_atom
win = s.root.create_window(0, 0, 400, 300, 0, s.root_depth, background_pixel=0x0000c8)
win.set_wm_name("caller"), win.set_wm_class("caller", "caller"), win.map(), d.sync()
def tell(name, *data):
    s.root.send_event(event.ClientMessage(window=win, client_type=A(name), data=(32, [*data] + [0] * (5 - len(data)))),
                      event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
while True:
    time.sleep(.03)
    for word in os.listdir(sys.argv[1]):
        os.remove(f"{sys.argv[1]}/{word}")
        if word == "hint": win.set_wm_hints(flags=Xutil.UrgencyHint)
        if word == "calm": win.set_wm_hints(flags=0)
        if word == "state": tell("_NET_WM_STATE", 1, A("_NET_WM_STATE_DEMANDS_ATTENTION"))
        if word == "stateoff": tell("_NET_WM_STATE", 0, A("_NET_WM_STATE_DEMANDS_ATTENTION"))
        if word == "active": tell("_NET_ACTIVE_WINDOW", 1, 0)
        d.sync()
"""


class Caller(Client):
    """asks for the user without anybody having clicked"""
    token = None

    def event(self, who, op, body):
        if self.objects.get(who, ("",))[0] == "xdg_activation_token_v1":
            length = struct.unpack("I", body[:4])[0]
            self.token = body[4:4 + length - 1].decode()
        super().event(who, op, body)

    def call_user(self, activation, surface):
        token = self.new("xdg_activation_token_v1", 1)
        self.call(activation, "get_activation_token", token), self.call(token, "commit"), self.sync()
        self.call(activation, "activate", text(self.token), surface), self.sync()


def asks(n):
    """the question about a window that doesn't answer"""
    line = next((l for l in n.msg("state").splitlines() if l.startswith("menu Hangs")), None)
    return line and [t for _, _, t in n.menu()]


def has(n, title, flag):
    win = n.win(title)
    return bool(win) and flag in win.flags


def lit(n, ws):
    """whether the bar shows that somebody calls on this workspace"""
    x, y = n.bar(f"workspace{ws - 1}")
    return any(max(abs(a - b) for a, b in zip(p, ALERT)) < 12 for p in n.pixels(round(x) - 9, round(y) - 8, 18, 16))


def hangs_and_comes_back(n):
    n.app("alpha"), n.settle()
    alpha = n.apps["alpha"]
    alpha.send_signal(signal.SIGSTOP)
    n.keys("super", "q")
    n.until(lambda: asks(n), "the question")
    title, *rows = asks(n)
    assert "alpha doesn't answer" in title and "Wait" in rows[0] and "Force it to quit" in rows[1], asks(n)
    assert has(n, "alpha", "stuck")
    n.keys("enter")
    n.until(lambda: not asks(n), "the question to go")
    assert n.win("alpha"), "waiting must not end it"
    # from now on it's known, so nobody has to wait for the question
    n.keys("super", "q")
    n.until(lambda: asks(n), "the question again", .6)
    # it answers, and closes as it was told to
    alpha.send_signal(signal.SIGCONT)
    n.until(lambda: not asks(n) and not n.win("alpha"), "it to close")

    # using it marks it, without a question
    n.app("beta"), n.settle(), n.still()
    beta, win = n.apps["beta"], n.win("beta")
    beta.send_signal(signal.SIGSTOP)
    time.sleep(2.1)
    n.click(win.content[0] + 50, win.content[1] + 50)
    n.until(lambda: has(n, "beta", "stuck"), "the mark")
    assert not asks(n), asks(n)
    beta.send_signal(signal.SIGCONT)
    n.until(lambda: not has(n, "beta", "stuck"), "the mark to go")
    assert n.win("beta")
    beta.send_signal(signal.SIGSTOP)
    n.keys("super", "q")
    n.until(lambda: asks(n), "the question about beta")
    n.keys("down"), n.keys("enter")
    n.until(lambda: not n.win("beta"), "it to be forced")
    assert beta.wait(5) == -signal.SIGKILL
    assert not asks(n)


def test_apps_that_hang(n):
    put(n, hang_after=1)
    hangs_and_comes_back(n)


def test_x11_apps_that_hang(n):
    n.use_x11()
    put(n, hang_after=1)
    hangs_and_comes_back(n)


def test_only_apps_that_hang(n):
    """one that is slow to close isn't stuck, and nobody is asked when it is off"""
    put(n, hang_after=1)
    n.kitty("one"), n.app("two"), n.settle()
    for _ in range(3):
        n.keys("a"), time.sleep(.5)
    assert not any("stuck" in w.flags for w in n.state())
    put(n, hang_after=0)
    two = n.apps["two"]
    two.send_signal(signal.SIGSTOP)
    n.keys("super", "q"), time.sleep(1.6)
    assert not asks(n) and not has(n, "two", "stuck")
    two.send_signal(signal.SIGCONT)
    n.until(lambda: not n.win("two"), "it to close")
    # locked in the meantime: the question waits
    put(n, hang_after=1)
    n.app("three"), n.settle()
    n.apps["three"].send_signal(signal.SIGSTOP)
    n.keys("super", "q"), n.msg("do", "lock")
    time.sleep(1.5)
    assert not asks(n), "nothing of the desktop shows while it is locked"
    n.apps["three"].send_signal(signal.SIGCONT)


def test_windows_that_call(n):
    c = Caller(random.Random(1), door(n))
    surface, _, _ = c.window()
    activation = c.bind("xdg_activation_v1")
    n.until(lambda: n.win("fuzz"), "its window")
    # in front it has the user already
    c.call_user(activation, surface)
    assert not has(n, "fuzz", "urgent")
    n.keys("super", "2"), n.still()
    assert not lit(n, 1)
    c.call_user(activation, surface)
    n.until(lambda: has(n, "fuzz", "urgent"), "the mark")
    n.still()
    assert n.ws == 2 and lit(n, 1) and not lit(n, 3)
    assert json.loads(n.msg("json"))["windows"][0]["urgent"] is True
    n.keys("super", "u"), n.still()
    assert n.win("fuzz") and n.ws == 1 and not has(n, "fuzz", "urgent") and not lit(n, 1)
    # thousands of them cost nothing
    n.keys("super", "2")
    for _ in range(600):
        token = c.new("xdg_activation_token_v1", 1)
        c.call(activation, "get_activation_token", token), c.call(token, "commit")
    c.sync()
    assert not c.error, c.error
    put(n, urgent="off"), c.call_user(activation, surface)
    assert not has(n, "fuzz", "urgent")


def test_x11_windows_that_call(n):
    n.use_x11()
    words = n.dir / "words"
    words.mkdir()
    n.spawn(["/usr/bin/python3", "-c", X11_CALLER, str(words)])
    n.wait_win("caller"), n.keys("super", "2"), n.still()
    n.app("other"), n.settle()
    for on, off in (("hint", "calm"), ("state", "stateoff")):
        (words / on).touch()
        n.until(lambda: has(n, "caller", "urgent"), f"the mark after {on}")
        (words / off).touch()
        n.until(lambda: not has(n, "caller", "urgent"), f"no mark after {off}")
    (words / "active").touch()
    n.until(lambda: has(n, "caller", "urgent"), "the mark after active")
    assert n.ws == 2 and has(n, "other", "visible"), "it must not come by itself"
    n.keys("super", "u")
    n.until(lambda: not has(n, "caller", "urgent") and n.ws == 1, "going there")
