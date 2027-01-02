"""The wallpaper, the sigil on it and the snow: that every setting of theirs can be seen, and that still things stay still."""

import re
import subprocess
import time
from pathlib import Path

from t_motion import BASE, share
from t_settings import choose, mark, write

BACK = (0x0b, 0x0e, 0x14)
RED, BLUE = (200, 30, 30), (30, 30, 200)


def put(n, **settings):
    for key, value in settings.items():
        n.msg("do", "set", key, value)


def colour(p):
    """what a pixel is: r, b, a gray, the background or something else"""
    if max(abs(a - b) for a, b in zip(p, BACK)) <= 3:
        return "-"
    if max(p) - min(p) <= 6:
        return "g"
    return "r" if p[0] > 150 and p[2] < 90 else "b" if p[2] > 150 and p[0] < 90 else "?"


def across(n):
    """from the left end to the right one, on both sides of the middle; and above and below it"""
    row = n.pixels(0, 540, 1920, 1)
    return "".join(colour(row[x]) for x in (20, 320, 860, 1060, 1915)) + " " + "".join(colour(n.pixel(860, y)) for y in (60, 1060))


def test_pictures_fit(n):
    file = n.dir / "home/two.png"
    subprocess.run(["magick", "-size", "200x100", f"xc:rgb{RED}", f"xc:rgb{BLUE}", "+append", file], check=True)
    put(n, wallpaper_as="picture", wallpaper=file)
    for settings, wanted in [
        (dict(wallpaper_fit="fill"), "rrrbb rr"),
        (dict(wallpaper_keep="left"), "rrrrr rr"),
        (dict(wallpaper_keep="right"), "bbbbb bb"),
        (dict(wallpaper_keep="center", wallpaper_fit="fit"), "rrrbb --"),
        (dict(wallpaper_fit="stretch"), "rrrbb rr"),
        (dict(wallpaper_fit="center"), "--rb- --"),
        (dict(wallpaper_fit="tile"), "rbrbb rr"),
        (dict(wallpaper_fit="fill", wallpaper_colors="gray"), "ggggg gg"),
        (dict(wallpaper_colors="own", wallpaper_dim="100"), "----- --"),
        (dict(wallpaper_dim="0"), "rrrbb rr"),
    ]:
        put(n, **settings)
        n.until(lambda: across(n) == wanted, f"{settings} to look like {wanted}", 5)
test_pictures_fit.nest = dict(config=BASE + "animations = off\n")


def test_all_kinds_of_pictures(n):
    """whatever ImageMagick can write here is found in the folder, and can be the wallpaper"""
    text = (Path(__file__).parent.parent / "src/art.rs").read_text()
    kinds = re.findall(r'"(\w+)"', text.split("PICTURES: &[&str] = &[")[1].split("];")[0])
    folder = n.dir / "home/All Kinds"
    folder.mkdir()
    done = []
    for i, kind in enumerate(kinds):
        file = folder / f"p{i}.{kind.upper() if i % 2 else kind}"
        if kind in ("svg", "svgz"):
            file.write_text('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="36"><rect width="64" height="36" fill="#c81e1e"/></svg>')
        else:
            subprocess.run(["magick", "-size", "64x36", f"xc:rgb{RED}", *([f"xc:rgb{BLUE}"] if kind == "gif" else []), f"{kind}:{file}"], capture_output=True)
        if file.exists() and file.stat().st_size:
            done.append(file)
    names = {f.suffix[1:].lower() for f in done}
    assert names >= {"png", "jpg", "webp", "gif", "bmp", "tiff", "avif", "heic", "jxl", "svg", "tga", "ico", "qoi", "ppm"}, sorted(set(kinds) - names)
    file = n.dir / "home/.config/runewm/config"
    file.write_text(file.read_text() + "wallpaper_as = picture\nwallpaper_fit = stretch\npicture_folder = ~/All Kinds\n")
    n.msg("do", "settings wallpaper")
    n.until(lambda: f"look ~/All Kinds/{done[0].name}" in n.msg("state"), "them in the gallery", 5)
    n.msg("do", "settings wallpaper"), n.still()
    for file in done:
        put(n, wallpaper="plain")
        n.until(lambda: colour(n.pixel(860, 540)) == "-", "the plain one", 5)
        put(n, wallpaper=file)
        gray = file.suffix.lower() in (".pgm", ".pbm")
        n.until(lambda: colour(n.pixel(860, 540)) == ("g" if gray else "r"), f"{file.name} on the screen", 8)


def test_picture_folders(n):
    file = n.dir / "home/.config/runewm/config"
    lines = lambda: [l for l in file.read_text().splitlines() if l.startswith("picture_folder")]
    seen = lambda name: f"/{name}" in n.msg("state")
    use = lambda *folders: file.write_text(BASE + "animations = off\n" + "".join(f"picture_folder = {f}\n" for f in folders))
    for folder in ("one", "two"):
        (n.dir / "home" / folder).mkdir()
        subprocess.run(["magick", "-size", "64x36", f"xc:rgb{RED}", n.dir / f"home/{folder}/in {folder}.png"], check=True)
    n.msg("do", "settings wallpaper"), n.still()
    assert not seen("in one.png")
    # the window that is open notices
    use("~/one")
    n.until(lambda: seen("in one.png") and not seen("in two.png"), "the first folder")
    use("~/one", "~/two")
    n.until(lambda: seen("in one.png") and seen("in two.png"), "both of them")
    # one that isn't there is nothing to complain about in the file, as it may be a disk that comes later
    use("~/one", "~/three"), n.still()
    n.until(lambda: seen("in one.png") and not seen("in two.png"), "the first one again")
    assert "Something in the settings" not in n.msg("state")
    # but whoever types it hears of it
    use(), n.until(lambda: not seen("in one.png"), "no folder at all")
    choose(n, "Add picture_folder")
    write(n, "~/nowhere"), n.keys("enter"), n.still()
    assert not lines() and any("no folder ~/nowhere" in t for _, _, t in n.menu()), n.menu()
    n.keys("ctrl", "a"), write(n, "~/two"), n.keys("enter"), n.keys("shift", "enter")
    n.until(lambda: lines() == ["picture_folder = ~/two"], "the line in the file")
    # a folder that goes round in circles, a file, and one full of things that aren't pictures
    (n.dir / "home/one/again").symlink_to(n.dir / "home/one"), (n.dir / "home/four").write_text("no")
    use("~/four", "/proc", "~/one")
    n.msg("do", "settings"), n.msg("do", "settings wallpaper")
    n.until(lambda: seen("in one.png") and not seen("in two.png"), "the first one alone")


def test_moving_wallpapers(n):
    part = lambda: n.pixels(200, 700, 900, 60)
    def moves():
        before = part()
        time.sleep(.3)
        return part() != before
    for name in ("ocean", "runes"):
        put(n, wallpaper=name, wallpaper_moves="on")
        n.until(moves, f"{name} to move", 6)
        # all three ways to make it stop
        for key, stop, go in [("wallpaper_moves", "off", "on"), ("calm", "on", "off"), ("animations", "off", "on")]:
            put(n, **{key: stop})
            n.still()
            assert not moves(), (name, key)
            put(n, **{key: go})
    # these never do
    for name in ("mountains", "yggdrasil", "stars"):
        put(n, wallpaper=name)
        n.still()
        assert not moves(), name
test_moving_wallpapers.nest = dict(config=BASE)


def test_wallpapers_change_their_way(n):
    put(n, wallpaper_time="3000", wallpaper="stars")
    n.still(12)
    for how in ("runes", "unroll", "glitch", "slide", "fade"):
        put(n, wallpaper_change=how, wallpaper="plain")
        assert "moving true" in n.msg("state"), how
        # one after the other, without waiting for the end
        put(n, wallpaper="stars")
    n.still(12)
    put(n, wallpaper_change="off", wallpaper="plain")
    n.still(3)
    assert share(n, 100, 500, 800, 60, BACK) > 0.99
test_wallpapers_change_their_way.nest = dict(config=BASE)


def test_the_sigil(n):
    ink = lambda x, y, w, h: share(n, x, y, w, h, (0xff, 0x00, 0x00))
    put(n, signature="████", signature_colors="#ff0000", signature_size="4")
    # 160 x 80 on the screen, and the pointer isn't in front of it
    n.go(5, 700)
    for place, area in [("topleft", (40, 85, 100, 40)), ("middle", (910, 520, 100, 40)), ("bottomright", (1780, 1000, 100, 40)), ("0,50", (40, 520, 100, 40))]:
        put(n, signature_place=place)
        n.until(lambda: ink(*area) > 0.95, f"the sigil at {place}", 4)
    # as far from the lower edge as from the right one
    put(n, signature="█", signature_size="1", signature_place="bottomright")
    red = lambda x, y, w, h: [i for i, p in enumerate(n.pixels(x, y, w, h)) if colour(p) == "r"]
    n.until(lambda: red(1800, 960, 120, 120), "a small one", 4)
    all = red(1800, 960, 120, 120)
    right, below = 119 - max(i % 120 for i in all), 119 - max(i // 120 for i in all)
    assert abs(right - below) <= 3, (right, below)
    put(n, signature="████", signature_size="4")
    # the first letter has the first colour, the last one the last
    put(n, signature_place="middle", signature_colors="#ff0000 #0000ff")
    n.until(lambda: colour(n.pixel(885, 540)) == "r" and colour(n.pixel(1035, 540)) == "b", "two colours", 4)
    put(n, signature="")
    n.until(lambda: share(n, 860, 480, 200, 120, BACK) == 1, "no sigil", 4)
    # nonsense is said, and changes nothing
    before = n.msg("get", "signature_place")
    n.msg("do", "set", "signature_place", "120,5", check=False)
    assert n.msg("get", "signature_place") == before
test_the_sigil.nest = dict(config=BASE + "animations = off\n")


def test_snow_your_way(n):
    red = lambda x, y, w, h: share(n, x, y, w, h, (0xff, 0x00, 0x00))
    n.app("over it", "--color", "#804040")
    n.still()
    put(n, snow_letters="█", snow_colors="#ff0000", snow_amount="300", snow_size="3", snow_speed="5", snow="on")
    x, y, w, h = n.win("over it").content
    put(n, snow_over="on")
    n.until(lambda: red(x + 50, y + 50, w - 100, h - 100) > 0.005, "snow in front of a window", 5)
    put(n, snow_over="off")
    n.until(lambda: red(x + 50, y + 50, w - 100, h - 100) == 0, "no snow in front of a window", 5)
    # all the wind there is, both ways, and up: nothing breaks, and it is still snowing
    for wind, way in [("400", "down"), ("-400", "up")]:
        put(n, snow_wind=wind, snow_way=way, snow_over="on")
        time.sleep(.5)
        assert red(20, 60, 1880, 1000) > 0.005, (wind, way)
    put(n, snow="off")
    n.still()
    assert red(20, 60, 1880, 1000) == 0
test_snow_your_way.nest = dict(config=BASE)


def test_colors_from_a_picture(n):
    """the accent goes along with the picture, and a color of the user's own doesn't"""
    def hue(at):
        r, g, b = n.pixel(*at)
        return "red" if r > g + 20 and r > b + 20 else "green" if g > r + 20 and g > b + 20 else "blue" if b > r + 20 else "grey"

    for colour in ["#e02020", "#20c020"]:
        subprocess.run(["magick", "-size", "200x100", "xc:" + colour, n.dir / f"{colour[1:]}.png"], check=True)
    # the mark of the workspace we are on is the accent
    n.still()
    x, y = n.bar("workspace0")
    mark = (x - 9, y - 7)
    assert hue(mark) == "blue", n.pixel(*mark)
    n.msg("do", f"set wallpaper {n.dir}/e02020.png"), n.msg("do", "set theme_match on")
    n.until(lambda: hue(mark) == "red", "a red accent", 5)
    n.msg("do", f"set wallpaper {n.dir}/20c020.png")
    n.until(lambda: hue(mark) == "green", "a green accent", 5)
    n.msg("do", "set accent #ff2020"), n.until(lambda: hue(mark) == "red", "our own accent", 5)
    n.msg("do", f"set wallpaper {n.dir}/e02020.png"), n.msg("do", "set theme_hue 90"), time.sleep(.6), n.still()
    assert n.pixel(*mark) == (255, 32, 32), n.pixel(*mark)
    # and back to the usual
    [n.msg("do", f"set {k}") for k in ("accent", "wallpaper stars", "theme_hue 0")]
    n.until(lambda: hue(mark) == "blue", "the theme as it is", 5)


def test_a_random_turn_is_never_the_same(n):
    folder = n.dir / "home/walls"
    folder.mkdir()
    for name in "abcd":
        (folder / f"{name}.txt").write_text(name)
    now = lambda: n.msg("get", "wallpaper").strip().rsplit("/", 1)[-1]
    put(n, wallpaper_folder=folder, wallpaper_order="random")
    seen = [now()]
    for _ in range(24):
        n.msg("do", "wallpaper")
        seen.append(now())
    assert all(a != b for a, b in zip(seen, seen[1:])), seen
    assert set("abcd") == {s[0] for s in seen[1:]}, seen
    # by hand it goes any way, whatever the order is
    put(n, wallpaper=folder / "a.txt")
    for word, wanted in [("next", "b.txt"), ("next", "c.txt"), ("previous", "b.txt"), ("previous", "a.txt"), ("previous", "d.txt")]:
        n.msg("do", "wallpaper", word)
        assert now() == wanted, (word, now())
    n.msg("do", "wallpaper", "random")
    assert now() != "d.txt"
test_a_random_turn_is_never_the_same.nest = dict(config=BASE + "animations = off\n")


def test_snow_stays_on_windows(n):
    n.app("under it", "--color", "#406080")
    n.msg("do", "float")
    n.still(3) if n.msg("get", "snow").strip() == "off" else time.sleep(.5)
    def lying():
        """how much snow there is right above the window"""
        x, y, w, h = n.win("under it").area
        return sum(p[0] > 110 and p[1] < 60 and p[2] < 60 for p in n.pixels(x + 200, y - 26, w - 400, 30)) / ((w - 400) * 30)
    assert lying() < 0.02
    put(n, snow_depth="2")
    n.until(lambda: lying() > 0.06, "snow on the window", 15)
    n.msg("do", "push", "right")
    n.until(lambda: lying() < 0.02, "it to fall off", 3)
    n.until(lambda: lying() > 0.06, "new snow", 15)
    # it goes with the snow, and it isn't left behind
    put(n, snow="off")
    n.still()
    assert lying() < 0.02
    put(n, snow="on")
    time.sleep(1)
    n.msg("do", "maximize"), n.msg("do", "close")
    n.until(lambda: not n.win("under it"), "it to close")
test_snow_stays_on_windows.nest = dict(config=BASE.replace("snow = off", "snow = on") + "snow_letters = ·\nsnow_amount = 1\nsnow_speed = 10\nsnow_colors = #ff0000\n")
for test in test_all_kinds_of_pictures, test_picture_folders:
    test.nest = dict(config=BASE + "animations = off\n")
