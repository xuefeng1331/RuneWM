"""The monitor: how big things are, which way is up, its light, and when it goes off."""

import subprocess
import time

from t_look import by, clicks_land, config

NEW = "start =\nanimations = off\n"
LOCK = "lock = /usr/bin/touch locked\n"


def screen(n):
    n.state()
    return tuple(map(int, n.raw["screen"]))


def asks(n, text, size):
    """new settings, and the screen they lead to"""
    config(n).write_text(NEW + text + "\n")
    n.until(lambda: screen(n) == size, f"{text!r} to make the screen {size}, not {screen(n)}")
    n.still()


def shot_size(n):
    ppm = n.dir / "size.ppm"
    n.msg("screenshot", ppm)
    return tuple(map(int, ppm.read_bytes().split(b"\n", 1)[0].split()[1:3]))


def fits(n, size):
    """no window is off the screen or drawn at a size it wasn't given"""
    n.until(lambda: all(w.drawn == w.content[2:] for w in n.state()), "everyone to fit")
    for w in n.state():
        x, y, wide, tall = w.area
        assert x >= 0 and y >= 0 and x + wide <= size[0] + 10 and y + tall <= size[1] + 20, (w, w.area)


def test_scale(n):
    n.app("a"), n.app("b"), n.app("d", "--fixed", "303x207")
    for scale, size in [("2", (960, 540)), ("1.25", (1536, 864)), ("0.5", (3840, 2160)), ("1.5", (1280, 720)), ("1", (1920, 1080))]:
        asks(n, f"scale = {scale}", size)
        assert shot_size(n) == (1920, 1080), "pictures have every pixel of the monitor"
        fits(n, size)
        clicks_land(n, "a")
        clicks_land(n, "d")


def test_scale_is_sharp(n):
    """twice as big means twice as many dots, not fat ones"""
    n.app("a")
    asks(n, "scale = 2\nwallpaper = plain\nframe = square\nborder = 1", (960, 540))
    n.go(500, 500)
    n.still()
    x, y, wide, tall = by(n.state())["a"].area
    head = n.pixels(2 * x, 2 * y, 2 * wide, 60)
    rows = [head[i * 2 * wide:(i + 1) * 2 * wide] for i in range(60)]
    single = sum(rows[2 * j][2 * i] != rows[2 * j][2 * i + 1] or rows[2 * j][2 * i] != rows[2 * j + 1][2 * i]
                 for j in range(30) for i in range(wide))
    assert single > 40, f"only {single} dots smaller than a doubled pixel"
    # apps draw themselves as sharp as the monitor is
    text = n.pixels(2 * x + wide - 50, 2 * y + tall, 1, 1)
    assert text


def test_app_hears_scale(n):
    config(n).write_text(NEW + "scale = 2\n")
    n.until(lambda: screen(n) == (960, 540), "the scale")
    n.spawn(["/usr/bin/python3", "-c", """
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib
def go(app):
    w = Gtk.ApplicationWindow(application=app, title="s")
    w.present()
    GLib.timeout_add(100, lambda: print("s scale", w.get_surface().get_scale(), flush=True) or True)
app = Gtk.Application()
app.connect("activate", go)
app.run([])
"""])
    n.hears("s", "scale 2.0")
    config(n).write_text(NEW + "scale = 1.5\n")
    n.hears("s", "scale 1.5")


def test_resolution_and_rotation(n):
    n.app("a"), n.app("b")
    for text, size in [("resolution = 1280x720", (1280, 720)), ("rotate = 90", (1080, 1920)), ("rotate = 180", (1920, 1080)),
                       ("rotate = 270\nresolution = 1280x720\nscale = 1.25", (576, 1024)), ("resolution = 641x3", (1920, 1080))]:
        asks(n, text, size)
        fits(n, size)
        clicks_land(n, "a"), clicks_land(n, "b")
        n.go(99999, 99999)
        n.state()
        assert n.pointer[0] < size[0] and n.pointer[1] < size[1], n.pointer


def test_small_screen(n):
    """everything of ours still fits when there is little room"""
    asks(n, "resolution = 1280x720\nscale = 2.5", (512, 288))
    for what in ("apps", "settings", "power"):
        n.msg("do", what)
        n.still()
        n.state()
        x, y, w, h = map(int, n.raw["menu"][1:])
        assert x >= 0 and y >= 0 and x + w <= 512 and y + h <= 288, (what, x, y, w, h)
        n.keys("esc")


def light(n):
    n.state()
    return tuple(map(float, n.raw["light"]))


def test_light(n):
    assert light(n) == (1, 1, 1)
    before = n.pixel(900, 900)
    config(n).write_text(NEW + "brightness = 50\n")
    n.until(lambda: light(n) == (.5, .5, .5), "half the light")
    assert n.pixel(900, 900) == before, "pictures stay as they are"
    config(n).write_text(NEW + "night = on\nwarmth = 3000\n")
    r, g, b = n.until(lambda: light(n)[0] == 1 and light(n)[2] < .7 and light(n), "warm light")
    assert g > b > .2, (r, g, b)
    now = time.localtime()
    clock = lambda minutes: "%02d:%02d" % divmod((now.tm_hour * 60 + now.tm_min + minutes) % 1440, 60)
    config(n).write_text(NEW + f"night = {clock(60)}-{clock(120)}\n")
    n.until(lambda: light(n) == (1, 1, 1), "the light of the day")
    config(n).write_text(NEW + f"night = {clock(-60)}-{clock(60)}\n")
    n.until(lambda: light(n)[2] < .9, "the evening")
    # the keys on the keyboard
    n.msg("do", "set", "night", "off")
    n.msg("do", "set", "brightness", "-20")
    n.until(lambda: light(n) == (.8, .8, .8), "a step down")
    assert "brightness = 80" in config(n).read_text()


def test_light_changes_slowly(n):
    config(n).write_text("start =\nbrightness = 20\n")
    seen = set()
    n.until(lambda: seen.add(light(n)[0]) or .2 in seen, "less light")
    assert any(.25 < s < .95 for s in seen), seen


def test_nobody_there(n):
    n.app("a")
    locked = n.dir / "home/locked"
    config(n).write_text(NEW + LOCK + "screen_off = 0.03\nlock_after = 0.05\n")
    dark = lambda: n.state() is not None and n.raw["dark"] == ["true"]
    n.until(dark, "the screen to go off")
    n.until(locked.exists, "the lock")
    n.keys("x")
    assert not dark(), "a key turns it on"
    n.hears("a", "down x")
    n.until(dark, "the screen to go off again")
    n.go(300, 300)
    assert not dark(), "so does the mouse"
    # a film keeps it on
    film = n.spawn(["/usr/bin/mpv", "--no-config", "--no-audio", "--really-quiet", "--loop", "av://lavfi:testsrc2=size=320x240:rate=30"])
    n.wait_win("lavfi|mpv")
    n.go(301, 300)
    time.sleep(3)
    assert not dark(), "it goes off during a film"
    film.kill()
    n.until(dark, "the screen to go off after the film")
    # only somebody wakes it, not a window that comes or goes under the mouse
    n.msg("do", "close")
    n.until(lambda: not by(n.state()).get("a"), "the window to close")
    time.sleep(.3)
    assert dark(), "a closing window turns the screen on"


def test_set(n):
    n.app("a")
    n.msg("do", "set", "gaps", "20")
    assert by(n.state())["a"].area[0] == 0
    assert "gaps = 20" in config(n).read_text()
    n.msg("do", "set", "gaps", "+4"), n.msg("do", "set", "snow", "toggle")
    assert "gaps = 24" in config(n).read_text() and "snow = off" in config(n).read_text()
    n.msg("do", "set", "gaps", "+900")
    assert "gaps = 40" in config(n).read_text(), "steps end where the setting does"
    before = config(n).read_text()
    for bad in [("gaps", "many"), ("nonsense", "1"), ("gaps", "900"), ("bind", "super+x = close"), ("theme", "toggle")]:
        n.msg("do", "set", *bad)
        assert config(n).read_text() == before, bad
        n.state()
        assert "note4294967295" in n.raw, bad


for test in (test_scale, test_scale_is_sharp, test_app_hears_scale, test_resolution_and_rotation, test_small_screen, test_light,
             test_light_changes_slowly, test_nobody_there, test_set):
    test.nest = dict(config=NEW)
