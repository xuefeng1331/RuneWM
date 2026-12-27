"""Looks for people who want more: frames with many colours, glass, shadows, own shaders, and a look for each window."""

import json
import time

from t_look import by, clicks_land, config

NEW = "start =\nanimations = off\nsnow = off\n"


def setup(n, lines):
    config(n).write_text(NEW + lines + "\n")
    n.top = 2
    time.sleep(.25)
    n.still()
    assert "note" not in n.msg("state"), n.msg("state")


def pixels(n, how="screenshot"):
    path = n.dir / "shot.ppm"
    n.msg(how, path)
    head, data = path.read_bytes().split(b"255\n", 1)
    wide = int(head.split()[1])
    return lambda x, y: tuple(data[(int(y) * wide + int(x)) * 3:][:3])


def near(a, b, much=14):
    return all(abs(x - y) <= much for x, y in zip(a, b))


def edge(n, name, dx=0, dy=300):
    """the colour of the line on the left of a window, some way down"""
    x, y, w, h = n.win(name).content
    return pixels(n)(x - 1 + dx, y + dy)


def test_frame_colors(n):
    setup(n, "border = 4\nframe_colors = #ff0000 #0000ff 90deg\nframe_colors_inactive = #00ff00\nshadow = 0\nanimations = off")
    n.app("a"), n.app("b")
    n.settle()
    at = pixels(n)
    x, y, w, h = n.win("^b$").content
    top, bottom = at(x - 2, y + 20), at(x - 2, y + h - 20)
    assert (near(top, (255, 0, 0), 40) and near(bottom, (0, 0, 255), 40)) or (near(top, (0, 0, 255), 40) and near(bottom, (255, 0, 0), 40)), (top, bottom)
    assert near(edge(n, "^a$"), (0, 255, 0)), edge(n, "^a$")
    # turning: it changes while nothing else does, and stands still when told to
    setup(n, "border = 4\nframe_colors = #ff0000 #0000ff\nshadow = 0\nframe_spin = 1\nanimations = on\nopen = off")
    n.app("d")
    time.sleep(.6)
    seen = {edge(n, "^d$") for _ in range(12) if not time.sleep(.06)}
    assert len(seen) > 4, seen
    setup(n, "border = 4\nframe_colors = #ff0000 #0000ff\nshadow = 0")
    n.settle()
    assert len({edge(n, "^d$") for _ in range(4) if not time.sleep(.06)}) == 1


test_frame_colors.nest = dict(config=NEW)


def test_round_and_shadow(n):
    setup(n, "radius = 20\nshadow = 40\nshadow_strength = 100\nshadow_color = #ff0000\nwallpaper = plain\nbackground = #202020\ntitle = off\nbuttons = off")
    n.app("a", "--fixed", "400x300", "--color", "#00ff00")
    n.settle()
    at, (x, y, w, h) = pixels(n), n.win("a").content
    assert near(at(x + w / 2, y + h / 2), (0, 255, 0))
    assert not near(at(x + 1, y + h - 2), (0, 255, 0), 60), "the app's corner is round, too"
    below = at(x + w / 2, y + h + 16)
    assert below[0] > 60 and below[1] < 60, f"no red shadow: {below}"
    # clicks land up to the corners
    clicks_land(n, "a")
    setup(n, "radius = 0\nshadow = 0\nwallpaper = plain\nbackground = #202020\ntitle = off\nbuttons = off")
    at, (x, y, w, h) = pixels(n), n.win("a").content
    assert near(at(x + 1, y + h - 2), (0, 255, 0)) and near(at(x + w / 2, y + h + 16), (0x20, 0x20, 0x20)), at(x + w / 2, y + h + 16)


test_round_and_shadow.nest = dict(config=NEW)


def test_gaps_and_bar(n):
    n.app("a"), n.app("b"), n.app("c")
    for look in ["gaps_out = 30", "gaps_out = 0\nbar_margin = 14", "gaps_out = 13\ngaps = 7\nbar_height = 33\nbar = bottom", "gaps_out = 80\ngaps = 40\nborder = 4\nradius = 40",
                 "bar = off\ngaps_out = 5", "bar_height = 60\nbar_margin = 30\nbar_opacity = 40", "screen_scale = 1.25\ngaps_out = 11", "screen_scale = 2\ngaps_out = 30"]:
        config(n).write_text(NEW + look.replace("screen_scale", "scale") + "\n")
        time.sleep(.3)
        n.until(lambda: all(w.drawn == w.content[2:] for w in n.state()), f"everyone to fit in {look!r}")
        n.still()
        wins = by(n.state())
        wide, tall = map(int, n.raw["screen"][:2])
        for w in wins.values():
            x, y, ww, h = w.area
            assert x >= 0 and y >= 0 and x + ww <= wide and y + h <= tall, (look, w, w.area)
        # nothing is over anything else, the bar included
        bars = [tuple(map(int, v)) for k, v in n.raw.items() if k.startswith("bar-")]
        spots = [w.area for w in wins.values()]
        for i, (x, y, ww, h) in enumerate(spots):
            for ox, oy, ow, oh in spots[:i] + bars:
                assert x + ww <= ox or ox + ow <= x or y + h <= oy or oy + oh <= y, (look, spots, bars)
        for name in "abc":
            clicks_land(n, name)


test_gaps_and_bar.nest = dict(config=NEW)


def test_own_shaders(n):
    folder = config(n).parent
    (folder / "red.frag").write_text("vec4 own(vec2 at, vec2 size, float t) { return vec4(1.0, 0.0, 0.0, 1.0); }\n")
    (folder / "waves.frag").write_text("vec4 own(vec2 at, vec2 size, float t) { return pic(at + vec2(0.0, sin(time * 9.0 + at.x * 30.0) * 0.05)) * t; }\n")
    setup(n, "screen_shader = red.frag")
    n.app("a")
    n.settle()
    assert near(pixels(n, "shown")(900, 600), (255, 0, 0)), pixels(n, "shown")(900, 600)
    # the file is changed while it is used
    (folder / "red.frag").write_text("vec4 own(vec2 at, vec2 size, float t) { return vec4(pic(at).bgr, 1.0); }\n")
    n.until(lambda: near(pixels(n, "shown")(900, 600), (0x80, 0x60, 0x40)), "the new shader")
    # one that is wrong says so, and everything else goes on
    n.expected = ["shader", "Shader", "compile", "[GL]"]  # every driver has its own words
    (folder / "red.frag").write_text("vec4 own(vec2 at, vec2 size, float t) { return nonsense; }\n")
    n.until(lambda: "note" in n.msg("state"), "a word about it")
    n.until(lambda: near(pixels(n, "shown")(900, 600), (0x40, 0x60, 0x80)), "a normal picture")
    # without a value it is off again
    n.msg("do", "set", "screen_shader")
    assert n.msg("get", "screen_shader").strip() == ""
    # one that isn't there
    n.expected += ["nothing.frag"]
    config(n).write_text(NEW + "screen_shader = nothing.frag\nopen = own\nclose = own\neffect_shader = waves.frag\nanimations = on\nopen_time = 600\n")
    time.sleep(.25)
    assert "nothing.frag" in n.msg("state")
    config(n).write_text(config(n).read_text().replace("screen_shader = nothing.frag\n", ""))
    n.until(lambda: "nothing.frag" not in n.msg("state"), "the message to go once the file is right")
    n.app("b")
    n.until(lambda: "moving true" in n.msg("state"), "it to come with the shader")
    n.still()
    n.settle()
    n.msg("do", "close")
    n.until(lambda: "b" not in by(n.state()), "it to close")
    n.still()


test_own_shaders.nest = dict(config=NEW)


def test_look_of_one(n):
    setup(n, "shadow = 0\nrule = title:two frame=double accent=#ff0000 accent2=#ff0000 border=4 radius=0\nrule = title:three frame=square frame_colors=#00ff00")
    for name in ["one", "two", "three"]:
        n.app(name)
    n.settle()
    assert near(edge(n, "three"), (0, 255, 0)), edge(n, "three")
    for name in ["one", "two", "three"]:
        clicks_land(n, name)
    n.click(*n.win("two").middle)
    n.still()
    assert near(edge(n, "two"), (255, 0, 0), 40), edge(n, "two")
    # wrong in a rule is as wrong as anywhere else
    config(n).write_text(NEW + "rule = title:two frame=triangle\nrule = title:one keyboard=de\n")
    n.until(lambda: "triangle" in n.msg("state") or "note" in n.msg("state"), "a word about it")
    n.settle()


test_look_of_one.nest = dict(config=NEW)


def test_glass(n):
    setup(n, "opacity = 50\nopacity_inactive = 50\nbehind = clear\nglass_tint = 0\nwallpaper = plain\nbackground = #ffffff\nshadow = 0")
    n.app("a", "--color", "#000000")
    n.settle()
    clear = pixels(n)(700, 600)
    assert near(clear, (128, 128, 128), 30), clear
    for look in ["behind = glass\nglass_blur = 60", "behind = glass\nglass_blur = 0\nglass_tint = 100", "behind = color", "behind = glass\nbar_opacity = 20\nbar_margin = 20", "behind = glass\nscale = 1.5",
                 "behind = glass\nrotate = 90"]:
        setup(n, "opacity = 50\nopacity_inactive = 50\n" + look)
        n.until(lambda: all(w.drawn == w.content[2:] for w in n.state()), f"it to fit in {look!r}")
        n.still()
        clicks_land(n, "a")
    # a float over a tile, both see-through, moved around
    setup(n, "opacity = 40\nopacity_inactive = 40\nbehind = glass\nanimations = on\nsnow = on")
    n.app("b", "--fixed", "400x300")
    for i in range(6):
        n.msg("do", "push left" if i % 2 else "push down")
        n.app(f"x{i}")
        n.msg("do", "close")
    assert json.loads(n.msg("json"))["windows"]


test_glass.nest = dict(config=NEW)
