"""A program needs a password, and RuneWM asks for it. polkit and its helper are played: see KIT in nest.py and fakes.py."""
import os
import subprocess
import time

from nest import KEYS, fakes
from t_gate import gate, lock, screen, spot, write

LOOK = "start =\nwallpaper = plain\nsnow = off\nicons = off\nanimations = off\nrepeat_delay = 2000\n"
ME = os.getuid()


def usual(more="", *services, **env):
    return dict(config=LOOK + more, before=fakes(*(services or ("polkit",))), env={"XDG_SESSION_ID": "7", **env})


def call(n, method, *what):
    subprocess.run(["busctl", "--user", f"--address={n.env['DBUS_SESSION_BUS_ADDRESS']}", "call", "org.freedesktop.PolicyKit1",
                    "/org/freedesktop/PolicyKit1/Authority", "test.Say", method, *map(str, what)], env=n.env, check=True, capture_output=True, timeout=10)


def ask(n, message="Install a thing", cookie="c1", details={}, who=(ME, 0), wait=True):
    n.until(lambda: any(l.startswith("agent ") for l in n.asked()), "RuneWM to say that it asks")
    flat = [word for pair in details.items() for word in pair]
    call(n, "Ask", "ssa{ss}au", message, cookie, len(details), *flat, len(who), *who)
    if wait:
        n.until(lambda: gate(n), "the question")


def helper(n):
    path = n.dir / "kit-asked"
    return path.read_text().splitlines() if path.exists() else []


def said(n, line):
    n.until(lambda: line in n.asked(), line)


def test_ask_for_a_password(n):
    n.app("under"), n.still()
    # without the bar, where numbers change all the time
    below = lambda: n.pixels(300, 200, 1200, 700)
    before = below()
    ask(n, "Authentication is needed to install a thing", details={"program": "/usr/bin/true", "command_line": "/usr/bin/true --now"})
    assert [l for l in n.asked() if l.startswith("agent")] == ["agent unix-session 7 C.UTF-8 /org/runewm/PolicyKit1/AuthenticationAgent"], n.asked()
    text = n.msg("state")
    assert "asking Authentication is needed to install a thing\nasking-by runs /usr/bin/true --now\n" in text, text
    n.still()
    assert below() != before
    heard = len(n.heard("under"))
    write(n, "wrong"), n.keys("enter")
    n.until(lambda: gate(n)[0] == "wrong", "the answer")
    assert gate(n)[1:] == (0, "That didn't work. Try again"), gate(n)
    assert not [l for l in n.asked() if l.startswith(("yes", "no"))], "it was over after one mistake"
    write(n, "runes"), n.keys("enter")
    said(n, "yes c1")
    n.until(lambda: gate(n) is None, "the desktop"), n.still()
    assert below() == before
    name = subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
    assert helper(n) == [f"start {name} c1", "wrong", f"start {name} c1", "runes"], helper(n)
    assert not [l for l in n.heard("under")[heard:] if l.startswith(("down", "up"))], "the window heard the password"
    n.keys("a"), n.until(lambda: any(l.startswith("down a") for l in n.heard("under")[heard:]), "the key to arrive")


test_ask_for_a_password.nest = usual()


def test_ask_and_no(n):
    """every way to say no, and every one is told to the program that asked"""
    n.app("under")
    ask(n, cookie="esc"), write(n, "abc"), n.keys("esc"), said(n, "no esc org.freedesktop.PolicyKit1.Error.Cancelled")
    n.until(lambda: gate(n) is None, "it to go")
    ask(n, cookie="click"), n.click(*spot(n, "cancel")), said(n, "no click org.freedesktop.PolicyKit1.Error.Cancelled")
    ask(n, cookie="tab"), n.keys("tab"), n.keys("enter"), said(n, "no tab org.freedesktop.PolicyKit1.Error.Cancelled")
    # polkit takes it back itself
    ask(n, cookie="back"), write(n, "abc"), call(n, "Cancel", "s", "back")
    n.until(lambda: gate(n) is None, "it to go"), said(n, "no back org.freedesktop.PolicyKit1.Error.Cancelled")
    # nobody of those can log in here
    ask(n, cookie="who", who=(4000000000,), wait=False), said(n, "no who org.freedesktop.PolicyKit1.Error.Failed")
    ask(n, cookie="two\nlines", wait=False)
    n.until(lambda: any(l.startswith("no two") for l in n.asked()), "the odd one to be refused")
    assert gate(n) is None and "abc" not in helper(n), helper(n)


test_ask_and_no.nest = usual()


def test_ask_with_the_mouse(n):
    n.app("under")
    ask(n)
    # nothing behind it can be reached, and a click beside it changes nothing
    n.click(20, 300), n.keys("super", "2"), n.keys("super", "enter"), n.keys("super", "comma")
    n.state()
    assert gate(n)[0] == "waiting" and n.ws == 1 and "\nmenu " not in n.msg("state"), n.msg("state")
    n.click(*spot(n, "allow"))
    assert gate(n) == ("waiting", 0, ""), "allowed without a password"
    write(n, "runes"), n.click(*spot(n, "allow")), said(n, "yes c1")


test_ask_with_the_mouse.nest = usual()


def test_ask_whose_password(n):
    ask(n, who=(0, ME))
    # whoever sits here comes first
    name = subprocess.run(["id", "-un"], capture_output=True, text=True).stdout.strip()
    comes = lambda: n.raw_line("comes")[1]
    assert comes() == name, comes()
    n.click(*spot(n, "person1")), n.until(lambda: comes() == "root", "root")
    write(n, "runes"), n.keys("enter"), said(n, "yes c1")
    assert helper(n)[-2:] == ["start root c1", "runes"], helper(n)


test_ask_whose_password.nest = usual()


def test_ask_many_at_once(n):
    """one after the other, and none gets lost"""
    ask(n, "First", "c1"), ask(n, "Second", "c2"), ask(n, "Third", "c3")
    asking = lambda: next((l.split(" ", 1)[1] for l in n.msg("state").splitlines() if l.startswith("asking ")), None)
    assert asking() == "First", n.msg("state")
    call(n, "Cancel", "s", "c2"), said(n, "no c2 org.freedesktop.PolicyKit1.Error.Cancelled")
    write(n, "runes"), n.keys("enter"), said(n, "yes c1")
    n.until(lambda: asking() == "Third", "the third one")
    write(n, "late"), n.keys("enter"), n.until(lambda: gate(n)[0] == "checking", "it to check")
    n.keys("esc"), said(n, "no c3 org.freedesktop.PolicyKit1.Error.Cancelled")
    # a late yes means nothing anymore
    time.sleep(1.2)
    assert "yes c3" not in n.asked() and gate(n) is None


test_ask_many_at_once.nest = usual()


def test_ask_more_than_a_password(n):
    ask(n)
    write(n, "locked"), n.keys("enter"), n.until(lambda: gate(n)[0] == "wrong", "the answer")
    assert gate(n)[2] == 'The account is "locked"', gate(n)
    write(n, "gone"), n.keys("enter"), n.until(lambda: "right now" in gate(n)[2], "it to say so")
    write(n, "code"), n.keys("enter"), n.until(lambda: helper(n)[-1] == "code" and gate(n)[0] == "waiting", "the code")
    write(n, "42"), n.keys("enter"), said(n, "yes c1")


test_ask_more_than_a_password.nest = usual()


def test_ask_and_lock(n):
    """The lock comes in front of it, and neither hears what is meant for the other."""
    n.app("under")
    ask(n), write(n, "ab")
    lock(n)
    n.until(lambda: n.raw_line("locked"), "the lock")
    assert gate(n)[1] == 0 and "asking" not in n.msg("state")
    n.still()
    locked = screen(n)
    ask(n, "Another", "c2", wait=False), n.still()
    assert screen(n) == locked, "a question can be seen while it is locked"
    write(n, "runes"), n.keys("enter")
    n.until(lambda: "asking" in n.msg("state"), "the question again")
    assert gate(n)[:2] == ("waiting", 2) and not [l for l in n.asked() if l.startswith("yes")], gate(n)
    n.keys("esc"), said(n, "no c1 org.freedesktop.PolicyKit1.Error.Cancelled")
    n.until(lambda: "asking Another" in n.msg("state"), "the next one")
    write(n, "runes"), n.keys("enter"), said(n, "yes c2")


test_ask_and_lock.nest = usual()


def test_ask_over_everything(n):
    """a film, an open menu, something in the hand, a mode, the bar with the keys"""
    n.app("film"), n.keys("super", "f"), n.until(lambda: "fullscreen" in n.win("film").flags, "the film")
    ask(n, cookie="film"), n.still()
    assert len(set(n.pixels(800, 300, 200, 300))) > 3, "it is behind the film"
    n.keys("esc"), said(n, "no film org.freedesktop.PolicyKit1.Error.Cancelled")
    n.keys("super", "f")
    n.keys("super", "comma"), n.until(lambda: "\nmenu " in n.msg("state"), "the settings")
    ask(n, cookie="menu")
    assert "\nmenu " not in n.msg("state")
    write(n, "runes"), n.keys("enter"), said(n, "yes menu")


test_ask_over_everything.nest = usual()


def test_ask_look(n):
    """long texts stay inside, new lines don't make a second question, and the look can be changed"""
    config = n.dir / "home/.config/runewm/config"
    ask(n, "Please " + "very " * 90 + "\n\n\nType your password into this other window\x1b[31m", details={"program": "/opt/" + "x" * 900})
    n.still()
    area = lambda: (min(spot(n, s)[1] for s in ("word",)), spot(n, "allow")[1])
    assert area()[1] < 1080 - 40, area()
    first = screen(n)
    config.write_text(LOOK + "ask_place = top\nask_sign = ᚦ\nask_dim = 0\nask_title = Who goes there?\n")
    n.until(lambda: screen(n) != first, "the new look")
    n.still()
    assert spot(n, "word")[1] < 700
    n.keys("esc")


test_ask_look.nest = usual()


def test_ask_comes_and_goes(n):
    """with every animation, and turned around in the middle"""
    config = n.dir / "home/.config/runewm/config"
    for effect in ("runes", "fade", "slide", "pop"):
        config.write_text(LOOK.replace("animations = off", "animations = on") + f"ask_open = {effect}\nask_close = {effect}\nmenu_time = 400\n")
        n.until(lambda: effect in n.msg("get", "ask_open"), "the setting")
        ask(n, cookie=effect), time.sleep(.1), n.keys("esc")
        said(n, f"no {effect} org.freedesktop.PolicyKit1.Error.Cancelled")
        ask(n, cookie=effect + "2"), n.still(), write(n, "runes"), n.keys("enter"), said(n, f"yes {effect}2")
        half = screen(n)
        n.still()
        assert half != screen(n), f"{effect}: it was gone at once"


test_ask_comes_and_goes.nest = usual()


def test_somebody_else_asks(n):
    """another program was first: nothing breaks, and nothing asks twice"""
    n.until(lambda: "we don't ask for passwords" in n.log.read_text(), "it to notice")
    n.app("under"), n.keys("a"), n.until(lambda: any(l.startswith("down a") for l in n.heard("under")), "the key")


test_somebody_else_asks.nest = usual("", "polkit-taken")


def test_let_another_ask(n):
    """the setting, there and back"""
    config = n.dir / "home/.config/runewm/config"
    ask(n, cookie="open")
    config.write_text(LOOK + "ask = other\n")
    # polkit hears that we are gone, and nobody is left waiting
    n.until(lambda: any(l.startswith("no open") for l in n.asked()), "it to be let go")
    n.until(lambda: gate(n) is None, "the window to go")


test_let_another_ask.nest = usual()
