"""What no reasonable person would do to it."""

import os
import random
import re
import signal
import subprocess
import sys
import time
from pathlib import Path

from nest import BINARY, Nest
from t_stress import files, memory, quick, settled

HERE = Path(__file__).parent
STILL = "start =\nanimations = off\nsnow = off\n"


def fuzz(n, seed):
    n.expected += ["Unknown dnd_action"]
    n.app("bystander", "--entry")
    before = settled(n)
    kid = subprocess.run([sys.executable, str(HERE / "fuzz.py"), str(seed), "25"], env=n.env | {"HOME": str(Path.home())}, capture_output=True, text=True, timeout=70)
    assert n.wm.poll() is None, "RuneWM died"
    assert not kid.returncode, kid.stderr[-1500:]
    print(kid.stdout.strip())
    # nobody else noticed
    n.until(lambda: [w.title for w in n.state()] == ["bystander"], "the others to go")
    n.keys("esc"), n.keys("esc")
    n.settle(), quick(n)
    n.click(*n.win("bystander").middle)
    n.keys("a")
    n.hears("bystander", "down a")
    n.until(lambda: files(n) <= before + 6, f"files to be closed, {before} before, {files(n)} now")


def test_fuzz_1(n):
    fuzz(n, 1 + int(os.environ.get("SEED", 0)))


def test_fuzz_2(n):
    fuzz(n, 2 + int(os.environ.get("SEED", 0)))


def test_fuzz_3(n):
    fuzz(n, 3 + int(os.environ.get("SEED", 0)))


def test_a_picture_that_shrinks(n):
    """An app that cuts its memory off while RuneWM reads from it."""
    n.app("bystander")
    code = f"""
import os, random, sys, time
sys.path.insert(0, {str(HERE)!r})
from fuzz import Client
c = Client(random.Random(1))
surface, shm, fd = c.window()
for size in (4096, 0):
    made, fd = c.buffer(shm, 600, 400)
    c.call(surface, "attach", made, 0, 0)
    c.call(surface, "damage_buffer", 0, 0, 600, 400)
    os.ftruncate(fd, size)
    try:
        c.call(surface, "commit"), c.sync()
    except OSError:
        break
"""
    subprocess.run([sys.executable, "-c", code], env=n.env | {"HOME": str(Path.home())}, timeout=20, capture_output=True)
    assert n.wm.poll() is None, "RuneWM died"
    n.until(lambda: [w.title for w in n.state()] == ["bystander"], "it to go")
    n.app("after"), n.settle(), quick(n)


def test_menus_in_a_circle(n):
    """A menu that is its own parent, and two that are each other's. Looking for the window below them never ended."""
    n.app("bystander")
    code = f"""
import random, sys
sys.path.insert(0, {str(HERE)!r})
from fuzz import Client
for many in (1, 2):
    c = Client(random.Random(1))
    base, compositor = c.bind("xdg_wm_base"), c.bind("wl_compositor")
    place = c.new("xdg_positioner", 1)
    c.call(base, "create_positioner", place), c.call(place, "set_size", 50, 50), c.call(place, "set_anchor_rect", 0, 0, 9, 9)
    shells = []
    for _ in range(many):
        surface, shell = c.new("wl_surface", 1), 0
        c.call(compositor, "create_surface", surface)
        shell = c.new("xdg_surface", 1)
        c.call(base, "get_xdg_surface", shell, surface)
        shells.append(shell)
    first = c.new("xdg_popup", 1)
    c.call(shells[0], "get_popup", first, shells[-1], place)
    if many == 2:
        c.call(shells[1], "get_popup", c.new("xdg_popup", 1), shells[0], place)
    try:
        c.sync()
    except OSError:
        pass
    print(c.error, flush=True)
"""
    said = subprocess.run([sys.executable, "-c", code], env=n.env | {"HOME": str(Path.home())}, timeout=20, capture_output=True, text=True)
    assert said.stdout.count("its own parent") == 2, said.stdout + said.stderr[-600:]
    n.app("after"), n.settle(), quick(n)


def config(n):
    return n.dir / "home/.config/runewm/config"


def every_setting(n):
    """the names of all of them, from the file RuneWM writes itself"""
    config(n).unlink()
    kid = subprocess.Popen([str(BINARY), "--headless"], env=n.env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    n.until(config(n).exists, "a new settings file")
    time.sleep(.3)
    os.killpg(kid.pid, signal.SIGTERM)
    kid.wait(5)
    return sorted(set(re.findall(r"^#?\s*([a-z_0-9]+) = ?", config(n).read_text(), re.M)))


ODD = ["", "0", "-1", "1", "99999999999999999999", "nan", "inf", "1e39", "on", "off", "1 2 3 4", "-1 -1 -1 -1", "🔥" * 60, "/", "/dev/zero", "/dev/null",
       "%n%s%9999d", "a" * 20000, "{title}{", "#zzzzzz", "#ff0000 #00ff00 45deg", "\x07\x1b[2J", "雪", "$x$$", "../../../../etc/passwd", "0 0 0 0", "100% 0%"]


def odd_values(n, part):
    n.expected += ["xkbcommon"]  # it has a lot to say about keyboards that don't exist
    config(n).write_text(STILL)
    names = every_setting(n)
    assert len(names) > 80, names
    config(n).write_text(STILL)
    time.sleep(.3)
    n.app("a"), n.app("b", "--fixed", "300x200")
    said = 0
    for name in names[part::2]:
        for value in ODD:
            if name == "include" and value.startswith("/dev"):
                continue
            answer = n.msg("do", "set", name, value, check=False) if value else n.msg("do", "set", name, check=False)
            said += bool(answer)
        assert n.wm.poll() is None, f"died of {name}"
        assert memory(n) < 600, f"{memory(n)} MB after {name}"
        quick(n)
        # back to normal, as somebody with an editor would do it
        config(n).write_text(STILL)
        n.until(lambda: n.msg("get", "animations").strip() == "off", f"the settings after {name}")
    n.keys("esc"), n.keys("esc")
    time.sleep(.3)
    n.until(lambda: "scale 1\n" in n.msg("state"), "the screen to be itself")
    n.settle()
    assert memory(n) < 400, memory(n)


def test_odd_values_1(n):
    odd_values(n, 0)


def test_odd_values_2(n):
    odd_values(n, 1)


def test_broken_files(n):
    """Whatever the settings file is, RuneWM goes on, and a good one counts at once."""
    n.app("a")
    file = config(n)
    rng = random.Random(4)
    get = lambda: n.msg("get", "gaps").strip()

    def folder():
        file.unlink(), file.mkdir()

    def pipe():
        file.unlink(), os.mkfifo(file)

    def circle():
        file.unlink(), file.symlink_to(file)

    def secret():
        file.write_text("gaps = 3\n"), file.chmod(0)

    ways = [lambda: file.write_bytes(rng.randbytes(50000)), lambda: file.write_bytes(b"\0" * 5000), lambda: file.write_text("gaps = 5\n" * 90000),
            lambda: file.write_text("=" * 9000 + "\n = = \n\n[x]\ngaps"), lambda: file.write_text("\ufeffgaps = 5\r\nborder = 2\r\n"),
            lambda: file.write_text("bind = " + "super+" * 3000 + "a = close\nrule = " + "app:x " * 3000), folder, pipe, circle, secret, file.unlink]
    for i, way in enumerate(ways):
        way()
        time.sleep(.25)
        assert n.wm.poll() is None, f"died of way {i}"
        quick(n)
        if file.is_dir() and not file.is_symlink():
            file.rmdir()
        elif file.is_symlink() or file.exists():
            file.unlink()
        file.write_text(STILL + f"gaps = {10 + i}\n")
        n.until(lambda: get() == str(10 + i), f"a good file after way {i}")
    n.settle()


def test_services_die(n):
    """The message bus, Xwayland and the sound go away in the middle of everything."""
    n.expected += ["zbus", "bus", "Xwayland", "X11", "x11", "portal"]
    n.app("a", "--entry")
    n.use_x11()
    n.app("old", GDK_BACKEND="x11")
    n.settle()
    for kid in subprocess.run(["pgrep", "-f", "Xwayland"], capture_output=True, text=True).stdout.split():
        try:
            if str(n.dir) in open(f"/proc/{kid}/environ").read():
                os.kill(int(kid), signal.SIGKILL)
        except OSError:
            pass
    n.until(lambda: "old" not in [w.title for w in n.state()], "the X11 window to go")
    n.kids[0].kill()
    time.sleep(.5)
    n.keys("super", "comma"), n.keys("esc")
    # some apps don't outlive their bus, but new ones can be started
    for name in ("DISPLAY", "GDK_BACKEND", "SDL_VIDEODRIVER", "QT_QPA_PLATFORM"):
        n.env.pop(name, None)
    n.app("b", "--entry")
    n.settle(), quick(n)
    n.click(*n.win("^b$").middle), n.keys("b")
    n.hears("b", "down b")


def test_strange_places(n):
    """Starting where things are missing: it runs, or it says why not, and never just falls over."""
    empty = n.dir / "empty"
    empty.mkdir()
    locked = n.dir / "locked"
    locked.mkdir(mode=0o500)
    ways = {"no home": {"HOME": None} | {f"XDG_{x}_HOME": str(n.dir / "homeless") for x in ("CONFIG", "STATE", "CACHE", "DATA")}, "home isn't there": {"HOME": "/nonexistent"}, "nothing may be written": {"HOME": str(locked)},
            "no runtime folder": {"XDG_RUNTIME_DIR": None}, "runtime folder isn't there": {"XDG_RUNTIME_DIR": "/nonexistent"},
            "no message bus": {"DBUS_SESSION_BUS_ADDRESS": "unix:path=/nonexistent"}, "no programs": {"PATH": str(empty)},
            "no language": {"LANG": None}, "odd language": {"LANG": "xx_YY.nope", "LC_ALL": "tlh"}, "no icons, no apps": {"XDG_DATA_DIRS": str(empty), "XCURSOR_PATH": str(empty)}}
    kids = {}
    for name, change in ways.items():
        env = {k: v for k, v in (n.env | change).items() if v is not None}
        env.pop("WAYLAND_DISPLAY")
        kids[name] = subprocess.Popen([str(BINARY), "--headless"], env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, start_new_session=True)
        time.sleep(.1)
    time.sleep(3)
    for name, kid in kids.items():
        alive = kid.poll() is None
        if alive:
            os.killpg(kid.pid, signal.SIGTERM)
        try:
            text = kid.communicate(timeout=8)[0]
        except subprocess.TimeoutExpired:
            os.killpg(kid.pid, signal.SIGKILL)
            raise AssertionError(f"{name}: it doesn't stop when asked to")
        assert "panicked" not in text, f"{name}: {text[-1500:]}"
        assert alive or "runewm: " in text, f"{name}: gone without a word: {text[-800:]}"
        print(f"note: {name}: {'runs' if alive else text.strip().splitlines()[-1][:150]}")


def test_apps_go_first(n):
    """When memory runs out, the kernel has to end apps and not the desktop."""
    n.use_x11()
    n.msg("exec", f"cat /proc/self/oom_score_adj > {n.dir}/adj")
    n.until(lambda: (n.dir / "adj").exists() and (n.dir / "adj").read_text().strip() == "500", "an app that goes first")
    kids = Path(f"/proc/{n.wm.pid}/task/{n.wm.pid}/children").read_text().split()
    x = [k for k in kids if "Xwayland" in Path(f"/proc/{k}/comm").read_text()]
    assert x and Path(f"/proc/{x[0]}/oom_score_adj").read_text().strip() == "500", (kids, x)
    # it doesn't put itself among them; under RuneWM the tests are an app, too
    assert Path(f"/proc/{n.wm.pid}/oom_score_adj").read_text() == Path("/proc/self/oom_score_adj").read_text()


def test_flood_of_messages(n):
    n.expected += ["zbus"]
    n.app("a")
    code = r"""
import random
from gi.repository import Gio, GLib
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
rng = random.Random(2)
V = GLib.Variant
odd = ["", "a", "x" * 60000, "<b>" * 500, "&#0;&lt;", "\x01\x02", "雪風" * 400, "\n" * 300, "<a href='" + "y" * 5000 + "'>"]
for i in range(400):
    hints = {}
    if rng.random() < .3: hints["urgency"] = V("y", rng.randrange(256))
    if rng.random() < .3: hints["image-data"] = V("(iiibiiay)", (rng.choice([-1, 0, 5, 99999]), rng.choice([-5, 5, 2**31 - 1]), 20, True, 8, 4, bytes(rng.choice([0, 100]))))
    if rng.random() < .2: hints["value"] = V("i", rng.choice([-5, 50, 900]))
    if rng.random() < .2: hints["urgency"] = V("s", "high")
    args = V("(susssasa{sv}i)", (rng.choice(odd)[:9000], rng.choice([0, 1, 5, 2**32 - 1]), rng.choice(odd)[:2000], rng.choice(odd), rng.choice(odd),
        [rng.choice(odd)[:3000] for _ in range(rng.choice([0, 0, 1, 2, 40]))], hints, rng.choice([-1, 0, 1, -2**31, 2**31 - 1, 500])))
    try:
        bus.call_sync("org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", args, None, 0, 4000, None)
    except GLib.Error as err:
        if "NoReply" in str(err) or "Timeout" in str(err): raise
"""
    subprocess.run(["/usr/bin/python3", "-c", code], env=n.env, check=True, timeout=50)
    quick(n)
    said = [l.split() for l in n.msg("state").splitlines() if l.startswith("note")]
    for note in said:
        x, y, w, h = map(int, note[1:5])
        # all of it can be seen, or nothing
        assert w == 0 or y >= 1080 or (x >= 0 and y >= 0 and x + w <= 1920 and y + h <= 1080), note[:5]
    for _ in range(40):
        spots = [l for l in n.msg("state").splitlines() if l.startswith("note")]
        if not spots:
            break
        x, y = map(int, spots[0].split()[1:3])
        n.go(x + 12, y + 12), n.click(x + 12, y + 12)
    n.settle(), quick(n)


def test_shown_is_right(n):
    """What was drawn bit by bit is the same picture as one drawn in one go, whatever things look like."""
    rng = random.Random(int(os.environ.get("SEED", 0)))
    pick = {"theme": "yuki paper phosphor sakura", "frame": "round square double retro own", "radius": "-1 0 5 30", "gaps": "0 8 33", "gaps_out": "0 20", "border": "0 1 3 8",
            "bar": "top bottom off", "bar_style": "pills solid slim", "behind": "color clear", "opacity": "100 70", "opacity_inactive": "100 40", "darken": "0 40",
            "shadow": "0 20 60", "title": "left center off", "buttons": "icons dots text off", "wallpaper": "mountains stars plain", "bar_opacity": "100 30"}
    whole, parts = n.dir / "whole.ppm", n.dir / "parts.ppm"
    n.app("a", "--color", "#ff8040"), n.app("b", "--entry"), n.app("c", "--fixed", "303x207")
    chords = [("super", "f"), ("super", "j"), ("super", "alt", "space"), ("super", "2"), ("super", "1"), ("super", "left"), ("super", "comma"), ("esc",), ("super", "t"),
              ("super", "shift", "right"), ("super", "d"), ("alt", "tab"), ("super", "space")]
    end, looks = time.time() + 40, 0
    while time.time() < end:
        lines = "".join(f"{k} = {rng.choice(v.split())}\n" for k, v in pick.items() if rng.random() < .5)
        config(n).write_text(STILL + lines)
        time.sleep(.1)
        done = []
        for _ in range(5):
            done.append(rng.choice(chords))
            n.keys(*done[-1])
            if rng.random() < .4:
                n.drag((rng.randrange(1900), rng.randrange(1060)), (rng.randrange(1900), rng.randrange(1060)))
        looks += 1
        for _ in range(25):
            n.still()
            n.msg("shown", parts), n.msg("screenshot", whole)
            a, b = parts.read_bytes()[-1920 * 1080 * 3:], whole.read_bytes()[-1920 * 1080 * 3:]
            # the graphics card rounds a corner this way or that way
            off = [] if a == b else [i // 3 for i in range(0, len(a), 3) if a[i:i + 3] != b[i:i + 3] and max(abs(a[i + k] - b[i + k]) for k in range(3)) > 3]
            if not off:
                break
            time.sleep(.1)  # a cursor that blinks, or the clock
        else:
            if (keep := os.environ.get("KEEP")):
                for one in (parts, whole):
                    Path(keep, one.name).write_bytes(one.read_bytes())
            raise AssertionError(f"{len(off)} wrong, x {min(i % 1920 for i in off)}-{max(i % 1920 for i in off)}, y {off[0] // 1920}-{off[-1] // 1920}\n{lines}{done}")
        n.keys("esc"), n.keys("esc")
    print(f"note: {looks} looks")


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.nest = dict(config=STILL)
