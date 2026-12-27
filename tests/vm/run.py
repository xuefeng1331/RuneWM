#!/usr/bin/env python3
"""tests/vm/run.py [part of a name...]: runs the tests below, each in its own virtual PC, two at a time."""
import concurrent.futures as cf, traceback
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
    return at(33, 3) > 500 and 0 < at(75, 3) < 200


def pointer(v):
    return v.msg("state").split("pointer ")[1].split("\n")[0]


def term(v):
    v.run("env WAYLAND_DISPLAY=wayland-1 LIBGL_ALWAYS_SOFTWARE=1 setsid kitty --config NONE -T one sh -c 'while read -r l; do echo \"$l\" >> /run/typed; done' >/dev/null 2>&1 &")
    until("kitty", lambda: "win" in v.msg("state"))
    time.sleep(.5)


def typed(v):
    return v.run("cat /run/typed 2>/dev/null").split()


def up(v, env=""):
    v.start(env)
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
        until("plugging in", lambda: v.log().count("INFO glyphwm::backend::drm: Virtual-1") == i + 2)
        until("the picture", lambda: ours(v))
    # away on another console while the cable is out
    v.key("ctrl", "alt", "f1")
    until("console 1", lambda: v.run("fgconsole") == "1")
    plug(v, False)
    v.run("chvt 3")
    until("noticing", lambda: v.log().count("no monitor") == 4)
    plug(v, True)
    until("the picture", lambda: ours(v))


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
    for n, leave in enumerate([lambda: v.key("ctrl", "alt", "backspace"), lambda: v.run("pkill -x glyphwm"), lambda: v.run("pkill -KILL -x glyphwm")]):
        v.run("rm -f /run/asked")
        up(v)
        assert "dbus-update-activation-environment --systemd" in until("telling systemd", lambda: v.run("cat /run/asked"))
        leave()
        until("the end", lambda: not v.run("pgrep -x glyphwm"))
        assert n == 2 or until("untelling systemd", lambda: "unset-environment" in v.run("cat /run/asked")), n
        v.run("chvt 2; chvt 3; echo hello > /dev/tty3; kbd_mode -C /dev/tty3 > /run/mode 2>&1")
        mode = v.run("cat /run/mode")
        assert "Unicode" in mode or "ASCII" in mode, mode


def test_two_desktops(v):
    """Another desktop is running: its programs must keep finding it. A name left behind by a dead one doesn't count."""
    v.run("echo WAYLAND_DISPLAY=wayland-1 > /run/user-env")
    up(v)
    until("telling systemd", lambda: "dbus-update" in v.run("cat /run/asked"))
    v.key("ctrl", "alt", "backspace")
    until("the end", lambda: not v.run("pgrep -x glyphwm"))
    v.run("rm /run/asked; echo WAYLAND_DISPLAY=other > /run/user-env; (python3 -c 'import socket,time; s=socket.socket(socket.AF_UNIX); s.bind(\"/run/user/0/other\"); s.listen(9); time.sleep(99)' &) ; sleep .5")
    up(v)
    time.sleep(.5)
    assert "dbus-update" not in v.run("cat /run/asked"), v.run("cat /run/asked")


def one(test):
    t, text = time.time(), ""
    with VM() as v:
        try:
            test(v)
            bad = [l for l in v.log().splitlines() if ("ERROR" in l or "panicked" in l) and "drop drm master" not in l]
            assert not bad, "\n".join(bad)
        except Exception:
            text = traceback.format_exc() + v.log()[-3000:] + v.console()[-500:]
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
