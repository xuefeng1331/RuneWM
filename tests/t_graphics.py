"""The graphics card loses everything: everything has to come back, from the windows to the letters."""

import os
import subprocess
import time

from nest import Nest
from t_paper import put
from t_rice import config
from t_stress import files, memory, settled


def whole(n, name):
    """the picture without the bar, where numbers change"""
    n.still()
    ppm = n.dir / f"{name}.ppm"
    n.msg("screenshot", ppm)
    head, body = ppm.read_bytes().split(b"\n", 1)
    width = int(head.split()[1])
    return body[width * 3 * 30:]


def differ(a, b):
    """how many of a thousand colors aren't the same"""
    assert len(a) == len(b)
    a, b = a[::7], b[::7]
    return sum(abs(x - y) > 6 for x, y in zip(a, b)) * 1000 // len(a)


def test_graphics_again(n):
    photo = n.dir / "photo.png"
    subprocess.run(["magick", "-size", "1920x1080", "gradient:#802020-#2040c0", photo], check=True)
    n.kitty("one"), n.app("two"), n.settle()
    n.msg("do", "float"), put(n, dock="on")
    for paper in "mountains", photo:
        put(n, wallpaper=paper), time.sleep(1)
        before = whole(n, "before")
        assert len(set(before[::3001])) > 20, "there is nothing to see"
        for _ in range(3):
            n.msg("do", "graphics")
        n.until(lambda: differ(before, whole(n, "after")) < 5, f"the same picture with {paper}", 3)
    assert n.log.read_text().count("graphics again") == 6
    # apps draw on it as before
    put(n, dock="off")
    n.keys("super", "q"), n.keys("super", "q"), n.app("three"), n.settle()
    assert n.win("three")


def test_graphics_in_between(n):
    """while everything moves, and while menus, the overview and a shader are there"""
    (config(n).parent / "blue.frag").write_text("vec4 own(vec2 at, vec2 size, float t) { return vec4(pic(at).rgb * vec3(.5, .5, 1.0), 1.0); }\n")
    put(n, animations="on", speed="0.5", dock="on", screen_shader="blue.frag")
    n.kitty("one"), n.app("two")
    for what in ("overview", "apps", "power", "settings", "control", "workspace 2", "workspace 1", "float", "maximize", "maximize", "fullscreen", "fullscreen", "close", "lock"):
        n.msg("do", *what.split()), time.sleep(.06)
        n.msg("do", "graphics"), time.sleep(.06)
        n.keys("esc")
        n.msg("do", "graphics")
    gate = next(l for l in n.msg("state").splitlines() if l.startswith("gate "))
    assert gate, "it is locked, and stays that way"
    n.still()
    assert max(map(max, n.pixels(0, 0, 400, 300))) > 20, "the lock screen is black"


def test_graphics_leave_nothing(_):
    """many times don't fill the memory, or keep the pictures of apps"""
    os.environ["RUNEWM_SOFTWARE"] = "1"  # there the pictures are in memory that can be counted
    with Nest(config="start =\nanimations = off\nsnow = off\n") as n:
        n.app("one"), n.app("two"), n.settle()
        for _ in range(10):
            n.msg("do", "graphics"), n.still()
        before, open_files = memory(n), settled(n)
        for _ in range(40):
            n.msg("do", "graphics"), n.still()
        assert memory(n) < before + 30 and settled(n) < open_files + 5, f"{before:.0f} MB and {open_files} files, then {memory(n):.0f} and {files(n)}"
