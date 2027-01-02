#!/usr/bin/env python3
"""tests/vm/run.py [part of a name...]: runs the tests below, each in its own virtual PC, two at a time."""
import concurrent.futures as cf, random, re, traceback
from vm import *

PORT = "/sys/class/drm/card0-Virtual-1/status"


def plug(v, on):
    v.run(f"echo {'detect' if on else 'off'} > {PORT}; udevadm trigger --action=change /sys/class/drm/card0")


def until(what, check, seconds=10):
    end = time.time() + seconds
    while not (got := check()):
        assert time.time() < end, f"waited {seconds} s for {what}"
        time.sleep(.1)
    return got


def ppm(v):
    v.qmp("screendump", filename=str(v.d / "s.ppm"))
    raw = (v.d / "s.ppm").read_bytes().split(b"\n", 3)
    return raw[1], raw[3]


def ours(v):
    """our bar is on the monitor: the current workspace is lit up, the one after the next isn't"""
    size, body = ppm(v)
    at = lambda x, y: sum(body[(y * int(size.split()[0]) + x) * 3:(y * int(size.split()[0]) + x) * 3 + 3]) if len(body) else 0
    return at(57, 20) > 500 and 0 < at(84, 10) < 200


def pointer(v):
    return v.msg("state").split("pointer ")[1].split("\n")[0]


def term(v):
    v.run("env WAYLAND_DISPLAY=wayland-1 LIBGL_ALWAYS_SOFTWARE=1 setsid kitty --config NONE -T one sh -c 'while read -r l; do echo \"$l\" >> /run/typed; done' >/dev/null 2>&1 &")
    until("kitty", lambda: "win" in v.msg("state"))
    time.sleep(.5)


def typed(v):
    return v.run("cat /run/typed 2>/dev/null").split()


def up(v, env="", **how):
    v.start(env, **how)
    until("the desktop", lambda: "listening" in v.log() and "screen" in v.msg("state"))


def test_mouse_and_keys(v):
    up(v)
    until("a picture", lambda: ours(v))
    was = pointer(v)
    v.move(100, 50)
    until("the mouse", lambda: pointer(v) != was)
    term(v)
    v.type("one\n")
    until("typing", lambda: typed(v) == ["one"])
    v.key("caps_lock")
    until("the light", lambda: "1" in v.run("cat /sys/class/leds/*capslock/brightness"))
    # what it writes down is for one person, and not too much of it
    assert v.run("stat -c %a /run/state/runewm") == "700", v.run("ls -la /run/state")
    v.msg("exec", "'true very-private'")
    until("the log", lambda: "starting true" in v.log())
    assert "very-private" not in v.log(), v.log()


def test_other_console(v):
    up(v)
    term(v)
    for i in range(3):
        v.key("ctrl", "alt", "f1")
        until("console 1", lambda: v.run("fgconsole") == "1")
        v.type("not\n")
        time.sleep(.2)
        v.run("chvt 3")
        until("the desktop again", lambda: ours(v))
        v.type(f"back{i}\n")
        until("typing", lambda: typed(v)[-1:] == [f"back{i}"])
    assert typed(v) == ["back0", "back1", "back2"], typed(v)


def test_unplug(v):
    up(v)
    term(v)
    for i in range(3):
        plug(v, False)
        until("unplugging", lambda: v.log().count("no monitor") == i + 1)
        v.type(f"blind{i}\n")
        until("typing without a monitor", lambda: typed(v)[-1:] == [f"blind{i}"])
        plug(v, True)
        until("plugging in", lambda: v.log().count("INFO runewm::backend::drm: Virtual-1") == i + 2)
        until("the picture", lambda: ours(v))
    # away on another console while the cable is out
    v.key("ctrl", "alt", "f1")
    until("console 1", lambda: v.run("fgconsole") == "1")
    plug(v, False)
    v.run("chvt 3")
    until("noticing", lambda: v.log().count("no monitor") == 4)
    plug(v, True)
    until("the picture", lambda: ours(v))


def test_lid(v):
    does, dark = v.laptop(), lambda: "\ndark true" in v.msg("state")
    # no fake card has the screen of a laptop, so this RuneWM takes the one there is for it
    v.run(f"LC_ALL=C sed 's/LVDS/Virt/g' {BIN} > /run/runewm-laptop; chmod +x /run/runewm-laptop")
    up(v, bin="/run/runewm-laptop")
    until("the picture", lambda: ours(v))
    for _ in range(2):
        does("lid", 1)
        until("the dark", dark)
        until("the monitor going off", lambda: not ours(v))
        does("lid", 0)
        until("the picture", lambda: not dark() and ours(v))
    # some say they are closed when they aren't
    does("lid", 1)
    until("the dark", dark)
    v.key("shift")
    until("the picture", lambda: not dark() and ours(v))
    # closed before it starts
    v.key("ctrl", "alt", "backspace")
    until("the end", lambda: not v.run("pgrep -x runewm-laptop"))
    up(v, bin="/run/runewm-laptop")
    until("the dark", dark)
    does("lid", 0)
    until("the picture", lambda: ours(v))


def test_lid_with_a_monitor(v):
    """on a monitor that isn't the laptop's own, nothing happens"""
    does = v.laptop()
    up(v)
    until("the picture", lambda: ours(v))
    does("lid", 1)
    until("hearing of it", lambda: "closed" in v.log())
    assert "\ndark false" in v.msg("state") and ours(v)


def test_touchpad(v):
    does = v.laptop()
    config = lambda text: v.run(f"mkdir -p /run/config/runewm; printf 'start =\\nmouse_accel = off\\n{text}' > /run/config/runewm/config")
    config("")
    up(v)
    state, here = lambda: v.msg("state"), lambda: v.msg("state").split("workspace ")[1].split("\n")[0]
    until("the picture", lambda: ours(v))
    was = pointer(v)
    does("touch", 1, 20, 10)
    until("the mouse", lambda: pointer(v) != was)
    # three fingers: workspaces and the overview
    does("touch", 3, -45), until("the next workspace", lambda: here() == "2")
    does("touch", 3, 45), until("the first workspace", lambda: here() == "1")
    does("touch", 3, 0, -40), until("the overview", lambda: "map true" in state())
    does("touch", 3, 0, 40), until("the desktop", lambda: "map true" not in state())
    # a tap is a click, unless it's turned off
    v.move(-3000, -3000), v.move(20, 20)
    does("touch", 1), until("the apps", lambda: "menu Apps" in state())
    v.key("esc"), until("no menu", lambda: "menu " not in state())
    config("touchpad_tap = off\\n"), time.sleep(.5)
    does("touch", 1), time.sleep(1)
    assert "menu " not in state(), state()
    # two fingers scroll
    bar = re.search(r"module-workspaces (\d+) (\d+) (\d+) (\d+)", state())
    x, y, w, h = map(int, bar.groups())
    v.move(-3000, -3000), v.move(x + w // 2, y + h // 2)
    does("touch", 2, 0, -12), time.sleep(.5)
    assert here() in "23", f"from workspace 1 to {here()} with 12 mm"
    # and not only there
    v.msg("do", "settings"), until("the settings", lambda: "\nsettings " in state())
    x, y, w, h = map(int, re.search(r"\nsettings (\d+) (\d+) (\d+) (\d+)", state()).groups())
    v.move(-3000, -3000), v.move(x + w * 2 // 3, y + h // 2), time.sleep(.5)

    def inside():
        size, body = ppm(v)
        wide = int(size.split()[0])
        return b"".join(body[(line * wide + x + w // 2) * 3:(line * wide + x + w - 40) * 3] for line in range(y + h // 2, y + h - 40))

    before = inside()
    time.sleep(.5)
    assert inside() == before, "it moves by itself"
    does("touch", 2, 0, -30), until("the settings to scroll", lambda: inside() != before)


def test_battery(v):
    up(v)
    until("the picture", lambda: ours(v))
    says = lambda text: text in v.msg("state")
    knob = lambda name, to: v.run(f"echo {to} > /sys/module/test_power/parameters/{name}")
    assert not says("module-battery") and not says("The battery")
    v.run("printf 'start =\\nsave_power = battery\\nsnow = on\\n' > /run/config/runewm/config")
    moving = lambda: len({ppm(v)[1] for _ in range(4) if not time.sleep(.2)}) > 2
    until("the snow", moving)
    v.run("modprobe test_power battery_capacity=20 battery_status=discharging ac_online=off")
    until("the battery", lambda: says("module-battery"))
    until("the snow to rest", lambda: not moving())
    assert not says("The battery")
    for level in [15, 7, 3]:
        knob("battery_capacity", level)
        until("the warning", lambda: says(f"The battery is at {level}%"))
    # plugged in: nothing to warn of, and the snow falls again
    knob("battery_status", "charging")
    until("the warning to leave", lambda: not says("The battery"))
    until("the snow", moving)
    knob("battery_status", "discharging"), until("the warning", lambda: says("The battery is at 3%"))
    v.run("rmmod test_power")
    until("no battery", lambda: not says("module-battery") and not says("The battery"))


def still_ours(v, what):
    """it draws, hears the keyboard, and has its window"""
    until(f"the picture after {what}", lambda: ours(v), 15)
    count = len(typed(v))
    v.type("on\n")
    until(f"typing after {what}", lambda: len(typed(v)) == count + 1)


def test_graphics_start_again(v):
    """as after a reset of the card, on the real screen"""
    up(v)
    term(v)
    for i in range(3):
        v.key("meta_l", "ctrl", "shift", "b")
        until("starting again", lambda: v.log().count("graphics again") == i + 1)
        still_ours(v, "a reset")
    # away on another console
    v.key("ctrl", "alt", "f1")
    until("console 1", lambda: v.run("fgconsole") == "1")
    v.msg("do", "graphics")
    v.run("chvt 3")
    still_ours(v, "a reset nobody saw")


def test_cable_in_the_middle(v):
    """it comes out while everything else happens"""
    up(v)
    term(v)
    v.msg("do", "set", "animations", "on")
    rng = random.Random(7)
    doings = [lambda: v.key("meta_l", "o"), lambda: v.key("meta_l", "spc"), lambda: v.key("esc"), lambda: v.key("meta_l", "2"), lambda: v.key("meta_l", "1"),
              lambda: v.msg("do", "fullscreen"), lambda: v.msg("do", "float"), lambda: v.msg("do", "graphics"), lambda: v.button(True), lambda: v.button(False),
              lambda: v.move(rng.randint(-300, 300), rng.randint(-200, 200)), lambda: v.msg("do", "set", "scale", rng.choice([1, 1.25, 2])),
              lambda: v.msg("do", "set", "resolution", rng.choice(["1024x768", "1280x800", "best"])), lambda: v.run("chvt 2; chvt 3")]
    plugged = True
    for _ in range(70):
        rng.choice(doings)()
        if rng.random() < .4:
            plugged = not plugged
            plug(v, plugged)
    plug(v, True)
    for name, value in (("scale", 1), ("resolution", "best")):
        v.msg("do", "set", name, value)
    v.button(False), v.key("esc"), v.key("esc"), v.key("meta_l", "1")
    if "fullscreen" in v.msg("state").split("win", 1)[1].split("\n")[0]:
        v.msg("do", "fullscreen")
    still_ours(v, "all that")


def test_start_without_monitor(v):
    plug(v, False)
    v.start()
    until("the desktop", lambda: "listening" in v.log())
    term(v)
    plug(v, True)
    until("the picture", lambda: ours(v))
    v.type("hi\n")
    until("typing", lambda: typed(v) == ["hi"])


def test_leaving(v):
    """Every way out gives the console back."""
    for n, leave in enumerate([lambda: v.key("ctrl", "alt", "backspace"), lambda: v.run("pkill -x runewm"), lambda: v.run("pkill -KILL -x runewm")]):
        v.run("rm -f /run/asked")
        up(v)
        until("telling systemd", lambda: "dbus-update-activation-environment --systemd" in v.run("cat /run/asked"))
        leave()
        until("the end", lambda: not v.run("pgrep -x runewm"))
        assert n == 2 or until("untelling systemd", lambda: "unset-environment" in v.run("cat /run/asked")), n
        v.run("chvt 2; chvt 3; echo hello > /dev/tty3; kbd_mode -C /dev/tty3 > /run/mode 2>&1")
        mode = v.run("cat /run/mode")
        assert "Unicode" in mode or "ASCII" in mode, mode


def test_crash_while_locked(v):
    """Started by hand from a console: nobody gets to the shell below."""
    people(v)
    v.run(f"printf '#!/bin/sh\\nexec {BIN} 2>/dev/null\\n' > /run/bin/go; chmod +x /run/bin/go")
    for shell in ("bash --norc -i", "zsh -f -i", "fish -N -i"):
        name = shell.split()[0]
        if not v.run(f"command -v {name}"):
            continue
        for lock, end in ((False, "pkill -KILL -x runewm"), (True, "pkill -KILL -x runewm"), (True, f"{BIN} msg quit")):
            v.run("rm -f /run/state/runewm/log")
            v.run(f"openvt -f -c 3 -s -- {shell}")
            pid = until(f"{name} to start", lambda: v.run(f"pgrep -x {name} -t tty3"))
            time.sleep(.7)  # until it has its prompt
            v.type("go\n")
            until("the desktop", lambda: "listening" in v.log() and "screen" in v.msg("state"))
            until("a picture", lambda: ours(v))
            v.msg("do", "lock")
            until("the lock", lambda: "gate " in v.msg("state"))
            assert v.run("pgrep -x lock-sentry"), "nobody looks after the console"
            if not lock:
                v.type("runes\n")
                until("the desktop again", lambda: "gate " not in v.msg("state"), 15)
            else:
                v.key("ctrl", "alt", "backspace"), time.sleep(.3)
                assert v.run("pgrep -x runewm"), "the shortcut for leaving works while it is locked"
            v.run(f"export WAYLAND_DISPLAY=wayland-1; {end}; unset WAYLAND_DISPLAY")
            until("RuneWM to end", lambda: not v.run("pgrep -x runewm"))
            until("the sentry to go", lambda: not v.run("pgrep -x lock-sentry"))
            there = pid in v.run(f"pgrep -x {name} -t tty3").split()
            assert there != lock, f"{name}, {'locked' if lock else 'not locked'}, {end}: the shell is {'still there' if there else 'gone'}"
            v.run(f"kill -KILL {pid}; chvt 2; chvt 3")
            print(name, "locked" if lock else "not locked", end.split()[-1], "fine")


test_crash_while_locked.expected = ["The X11 server closed the connection"]


def test_card_is_taken(v):
    """Somebody else holds the card for the first second, such as a login screen that is still closing."""
    v.run("chvt 3")
    v.run("python3 -c 'import time; card = open(\"/dev/dri/card0\", \"rb+\", 0); time.sleep(1.2)' >/dev/null 2>&1 & sleep .3")
    up(v)
    until("a picture", lambda: ours(v))
    assert "isn't ready" in v.log(), "nobody was in the way"


test_card_is_taken.expected = ["Permission denied", "busy"]


def test_nothing_stays(v):
    """Xwayland goes with the desktop even in the middle of its start, or it takes the card from the next one."""
    for _ in range(3):
        v.start()
        # all in one go, as it only needs a moment to get to the card
        left = v.run("for i in $(seq 1000); do pgrep -x Xwayland >/dev/null && break; sleep .01; done; pkill -KILL -x runewm; sleep .05; pgrep -ax Xwayland")
        # one in [] is about to be gone: it has no memory and no files anymore
        left = "\n".join(l for l in left.splitlines() if not l.endswith("[Xwayland]"))
        assert not left, left
        v.run("chvt 2; chvt 3")


def test_x11_leaves_the_card_alone(v):
    """Whoever opens this card while another console is in front gets the right to the screen, and then RuneWM stays dark."""
    v.run("mount -t debugfs none /sys/kernel/debug")
    up(v)
    until("X11", lambda: "X11 apps on" in v.log())
    for n in range(3):
        v.run("chvt 2; sleep .3; pkill -KILL -x Xwayland; sleep .9")
        # the next one starts after a second
        owners = v.run("for i in $(seq 600); do awk '$4 == \"y\" {print $1}' /sys/kernel/debug/dri/0/clients; done | sort | uniq -c")
        assert not owners, f"it belongs to {owners}"
        v.run("chvt 3")
        until("it to show", lambda: ours(v), 3)
        until("X11 again", lambda: v.log().count("X11 apps on") == n + 2)


# the one that was ended
test_x11_leaves_the_card_alone.expected = ["xwm", "X11", "x11rb", "xwayland", "Xwayland"]


def test_start_while_switching(v):
    """The consoles go back and forth while it starts, as they do on some login screens."""
    for ms in (0, 20, 40):
        for first in ("chvt 2; ", ""):
            # gently: seatd 0.9.3 falls over itself when somebody is killed in the middle of this
            v.run("pkill -x runewm")
            until("the one before to end", lambda: not v.run("pgrep -x runewm"))
            v.run("chvt 3; sleep .3")
            v.run(f"rm -f /run/switched; {first}(sleep {ms / 1000}; chvt 2; sleep .4; chvt 3; touch /run/switched) >/dev/null 2>&1 &")
            try:
                up(v)
            except AssertionError:
                # it does that at other times too ("tty >= 0" in its log), which is nothing we could do about
                assert not v.run("pgrep -x seatd"), "seatd lives, so it is our fault\n" + v.run("tail -5 /run/seatd.log")
                print("note: seatd fell over")
                v.run("rm -f /run/seatd.sock; setsid seatd >/run/seatd.log 2>&1 & sleep .5")
                continue
            # on a busy PC this takes longer than it sleeps
            until("the consoles to calm down", lambda: v.run("ls /run/switched 2>/dev/null"))
            try:
                until("it to show", lambda: ours(v), 2)
            except AssertionError:
                # seatd gave it the console that was in front at that moment
                v.run("chvt 2")
                until("it to show", lambda: ours(v), 3)
                v.run("chvt 3")


# what the kernel says to those who aren't in front
test_start_while_switching.expected = ["Permission denied", "can't use the monitor"]


def test_fuzz_x11(v):
    """X11 apps that make no sense, in here because their windows may take all memory there is."""
    up(v)
    fuzz = Path(__file__).resolve().parents[1] / "fuzz_x11.py"
    until("Xwayland", lambda: re.search(r"^x11 :\d+$", v.msg("state"), re.M))
    for seed in (1, 2):
        display = until("Xwayland", lambda: re.search(r"^x11 (:\d+)$", v.msg("state"), re.M))[1]
        # like every app that RuneWM starts, they go before it when there is no memory left
        said = v.run(f"(echo 500 > /proc/self/oom_score_adj; RUNEWM_IN_VM=1 DISPLAY={display} exec python3 {fuzz} {seed + int(os.environ.get('SEED', 0))} 15) 2>&1 | tail -5", 60)
        print(said, "| it uses", v.run("ps -o rss= -p $(pgrep -x runewm)").strip(), "kB | Xwayland gone", v.log().count("Xwayland is gone"), "times |", v.run("dmesg | grep -c 'Out of memory'"), "times out of memory")
        assert "X11 apps did" in said or v.run("dmesg | grep 'Killed process.*python'"), said
        assert v.run("pgrep -x runewm") and "screen" in v.msg("state"), "RuneWM died"
    until("the others to go", lambda: "\nwindow " not in v.msg("state"), 10)
    assert ours(v), "nothing on the screen"


# Xwayland may go down with them, not RuneWM
test_fuzz_x11.expected = ["[GL]", "xwm", "X11", "x11rb", "xwayland", "Xwayland"]


def test_two_desktops(v):
    """Another desktop is running: its programs must keep finding it. A name left behind by a dead one doesn't count."""
    v.run("echo WAYLAND_DISPLAY=wayland-1 > /run/user-env")
    up(v)
    until("telling systemd", lambda: "dbus-update" in v.run("cat /run/asked"))
    v.key("ctrl", "alt", "backspace")
    until("the end", lambda: not v.run("pgrep -x runewm"))
    v.run("rm /run/asked; echo WAYLAND_DISPLAY=other > /run/user-env; (python3 -c 'import socket,time; s=socket.socket(socket.AF_UNIX); s.bind(\"/run/user/0/other\"); s.listen(9); time.sleep(99)' &) ; sleep .5")
    up(v)
    time.sleep(.5)
    assert "dbus-update" not in v.run("cat /run/asked"), v.run("cat /run/asked")


def test_another_takes_over(v):
    """Hyprland started after us: on our way out, what systemd tells its programs is no longer ours to clear."""
    ours = "/run/user/0/runewm-wayland-1.portals"
    told = f"WAYLAND_DISPLAY=wayland-1\\nXDG_CURRENT_DESKTOP=RuneWM\\nXDG_DESKTOP_PORTAL_DIR={ours}\\n"
    for theirs, gone, kept in [
        # nobody else came: everything goes
        (told, ["unset-environment WAYLAND_DISPLAY", "stop xdg-desktop-portal"], []),
        # somebody did, and still has the folder that only we know
        (told.replace("wayland-1", "wayland-7", 1).replace("=RuneWM", "=Hyprland"),
         ["unset-environment XDG_DESKTOP_PORTAL_DIR", "try-restart xdg-desktop-portal"], ["WAYLAND_DISPLAY", " stop "]),
        # or has put everything right
        ("WAYLAND_DISPLAY=wayland-7\\nXDG_CURRENT_DESKTOP=Hyprland\\n", [], ["unset", " stop ", "try-restart"]),
    ]:
        v.run("rm -f /run/user-env /run/asked")
        up(v)
        until("telling systemd", lambda: "dbus-update" in v.run("cat /run/asked 2>/dev/null"))
        time.sleep(.5)
        v.run(f"rm /run/asked; printf '{theirs}' > /run/user-env")
        v.key("ctrl", "alt", "backspace")
        until("the end", lambda: not v.run("pgrep -x runewm"))
        time.sleep(.5)
        asked = v.run("cat /run/asked")
        assert all(g in asked for g in gone) and not any(k in asked for k in kept), (theirs, asked)
        assert not v.run("ls /run/user/0 | grep -E '^(wayland|runewm)-'"), v.run("ls /run/user/0")


def test_screen_settings(v):
    """Another size, another way up, warm light, and a monitor that goes to sleep."""
    up(v)
    until("a picture", lambda: ours(v))
    settings = lambda text: v.run(f"printf '{text}' > /run/config/runewm/config")
    size = lambda: tuple(map(int, ppm(v)[0].split()))
    says = lambda what: re.search(rf"^{what} (.*)$", v.msg("state"), re.M)[1].strip()

    def dot(x, y):
        (w, _), body = size(), ppm(v)[1]
        return tuple(body[(y * w + x) * 3:(y * w + x) * 3 + 3])

    first = size()
    assert first == (1280, 800), first
    # whoever is logged in for real doesn't get typed for
    for word in ("key 30 1", "motion 5 5", "button 272 1", "axis 1", "swipe begin 3"):
        assert "is for tests" in v.msg(f"{word} 2>&1"), word
    plain = "wallpaper = plain\\nanimations = off\\nbackground = #c0c0c0\\n"
    settings(plain)
    until("the plain desktop", lambda: dot(640, 700) == (0xc0,) * 3)
    settings(plain + "resolution = 1024x768\\n")
    until("the other size", lambda: size() == (1024, 768) and says("screen") == "1024 768")
    settings(plain + "rotate = 90\\n")
    until("the other way up", lambda: size() == (1280, 800) and says("screen") == "800 1280")
    # the bar is at the side of the monitor now, next to the sign of its first part
    until("the bar at the side", lambda: sum(dot(31, 776)) < 200)
    settings(plain + "rotate = 180\\n")
    until("upside down", lambda: says("screen") == "1280 800" and sum(dot(1240, 780)) < 300)
    settings(plain + "scale = 2\\n")
    until("twice as big", lambda: says("screen") == "640 400")
    settings(plain + "brightness = 50\\n")
    until("half the light", lambda: all(abs(c - 0x60) <= 2 for c in dot(640, 700)))
    settings(plain + "night = on\\nwarmth = 3000\\n")
    until("warm light", lambda: dot(640, 700)[0] >= 0xbd and dot(640, 700)[2] < 0x90)
    settings(plain + "screen_off = 0.03\\n")
    until("the monitor to go off", lambda: v.run("cat /sys/class/drm/card0-Virtual-1/dpms") == "Off" or v.run("cat /sys/class/drm/card0-Virtual-1/enabled") == "disabled")
    v.key("a")
    until("the monitor to come back", lambda: v.run("cat /sys/class/drm/card0-Virtual-1/enabled") == "enabled" and dot(640, 700) == (0xc0,) * 3, 2)
    # away on another console while it is off
    until("the monitor to go off again", lambda: says("dark") == "true")
    v.run("chvt 1")
    until("console 1", lambda: v.run("fgconsole") == "1")
    v.run("chvt 3")
    until("the desktop again", lambda: dot(640, 700) == (0xc0,) * 3, 2)


def test_one_change_after_a_switch(v):
    """The first frame after a switch is the only one if nothing moves, so nothing may wait for a second one."""
    up(v)
    until("a picture", lambda: ours(v))
    plain = "wallpaper = plain\\nanimations = off\\nstart =\\n"

    def below():
        size, body = ppm(v)
        w, h = map(int, size.split())
        return w, tuple(body[((h - 100) * w + w // 2) * 3:][:3])

    for i in range(10):
        wide, grey = (1024, 1280)[i % 2], 0x40 + 12 * i
        v.run(f"printf '{plain}resolution = {('1024x768', '1280x800')[i % 2]}\\nbackground = #c0c0c0\\n' > /run/config/runewm/config")
        until("the other size", lambda: below() == (wide, (0xc0,) * 3), 4)
        time.sleep(.2)
        v.run(f"printf '{plain}resolution = {('1024x768', '1280x800')[i % 2]}\\nbackground = #{grey:02x}{grey:02x}{grey:02x}\\n' > /run/config/runewm/config")
        until("the one change", lambda: below() == (wide, (grey,) * 3), 4)


def test_mouse_settings(v):
    """what libinput does with them can only be seen with a real mouse"""
    up(v)
    until("a picture", lambda: ours(v))
    at = lambda: float(pointer(v).split()[0])

    def way(text, far=300):
        """how far the pointer goes for the same way on the table"""
        v.run(f"printf 'start =\\n{text}' > /run/config/runewm/config")
        time.sleep(.4)
        v.move(-3000, 0)
        until("the edge", lambda: at() == 0)
        v.move(far, 0)
        return until("the mouse", at)

    flat = way("mouse_accel = off\\n")
    assert abs(flat - 300) < 5, flat
    fast, slow = way("mouse_accel = off\\nmouse_speed = 1\\n"), way("mouse_accel = off\\nmouse_speed = -0.5\\n")
    assert abs(fast - 2 * flat) < 10 and abs(slow - flat / 2) < 5, (flat, fast, slow)
    menu = lambda: "menu Apps" in v.msg("state")
    # the first part of the bar opens the apps, with the button that counts as the left one
    for text, button in [("", "left"), ("left_handed = on\\n", "right")]:
        way("mouse_accel = off\\n" + text, 24)
        v.run("true")
        v.move(0, -3000), v.move(0, 18)
        v.button(True, button), v.button(False, button)
        until(f"the {button} button", menu)
        v.key("esc")
        until("the menu to close", lambda: not menu())


def people(v):
    """people of its own for this PC, whose password is "runes": nobody can read the real ones, and nobody should"""
    v.run("H=$(openssl passwd -6 runes); (grep -E '^(root|nobody|dbus|systemd-[a-z]*|polkitd):' /etc/passwd; echo 'tester:x:1000:1000:Tess Ter:/run/tester:/bin/bash') > /run/passwd")
    v.run("(echo \"root:$H:19000::::::\"; echo \"tester:$H:19000::::::\") > /run/shadow; chmod 600 /run/shadow; mkdir -p /run/tester; chown 1000:1000 /run/tester")
    v.run("mount --bind /run/passwd /etc/passwd; mount --bind /run/shadow /etc/shadow; mkdir -p /run/faillock; install -o 1000 -g 1000 -m 600 /dev/null /run/faillock/tester")


def test_lock_for_real(v):
    """with the real PAM, and the real keyboard"""
    people(v)
    up(v)
    gate = lambda: next((l.split(" ", 3)[1:] for l in v.msg("state").splitlines() if l.startswith("gate ")), None)
    until("a picture", lambda: ours(v))
    v.key("meta_l", "l")
    until("the lock", gate)
    v.type("wrong\n")
    until("no", lambda: gate()[0] == "wrong", 15)
    assert not v.run("cat /run/user/0/runewm-*.sock 2>/dev/null; pgrep -af ask-pam | grep -c wrong").strip("0 \n"), "the password can be seen from outside"
    # another console and back: still locked
    v.run("chvt 2"), time.sleep(.5), v.run("chvt 3"), time.sleep(.5)
    assert gate(), "it isn't locked anymore"
    v.type("runes\n")
    until("the desktop", lambda: not gate(), 15)
    until("a picture", lambda: ours(v))
    # and somebody who isn't root, with the helper alone
    ask = lambda words: v.run(f"printf '{words}\\n' | setpriv --reuid 1000 --regid 1000 --clear-groups env -i PATH=/usr/bin {BIN} --ask-pam")
    assert ask("runes").splitlines()[-1].strip() == "ok", ask("runes")
    for _ in range(4):
        said = ask("wrong")
        assert said.splitlines()[-1].startswith("no "), said
    said = ask("runes")
    assert "locked" in said and said.splitlines()[-1].startswith("no "), said


from logins import *  # noqa: E402, F403


def one(test):
    t, text = time.time(), ""
    real = getattr(test, "systemd", False)
    with VM(systemd=real, **getattr(test, "pc", {})) as v:
        log = lambda: v.run("cat /home/*/.local/state/runewm/log; journalctl -b -o cat -u runewm-login --no-pager") if real else v.log()
        try:
            test(v)
            bad = [l for l in ("" if getattr(v, "off", False) else log()).splitlines() if ("ERROR" in l or "panicked" in l or "never got to the screen" in l) and "drop drm master" not in l
                   and not any(e in l for e in getattr(test, "expected", []))]
            assert not bad, "\n".join(bad)
        except Exception:
            text = traceback.format_exc() + (log()[-3000:] if v.p.poll() is None else "it is off\n") + v.console()[-500:]
            if v.p.poll() is None:
                v.shot(f"/tmp/{test.__name__}.png")
    return test.__name__, time.time() - t, text


if __name__ == "__main__":
    if not (Q / "bin/qemu-system-x86_64").exists():
        sys.exit("there is no QEMU, see tests/vm/vm.py")
    tests = [f for n, f in list(globals().items()) if n.startswith("test_") and (not sys.argv[1:] or any(a in n for a in sys.argv[1:]))]
    failed = 0
    with cf.ThreadPoolExecutor(2) as pool:
        for name, took, text in pool.map(one, tests):
            print("FAIL" if text else "ok  ", name, f"({took:.1f}s)", text and "\n" + text, flush=True)
            failed += bool(text)
    print(len(tests) - failed, "passed,", failed, "failed")
    sys.exit(failed > 0)
