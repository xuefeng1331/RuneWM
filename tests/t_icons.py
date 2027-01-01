"""Icons and widgets on the wallpaper: opening, dragging, picking, renaming, the trash, menus, corners and wallpapers."""
import os, subprocess, time

from nest import KEYS, fakes

NEW = "start =\nwallpaper = stars\nsnow = off\nanimations = off\nfiles = files\n"
RIGHT = 0x111


def config(n):
    return n.dir / "home/.config/runewm/config"


def desk(n):
    return n.dir / "home/Desktop"


def before(n):
    fakes("player")(n)
    for name in "files", "xdg-open", "opened":
        (n.dir / "bin" / name).write_text(f'#!/bin/sh\necho "{name} $*" >> {n.dir}/stubs\n')
        (n.dir / "bin" / name).chmod(0o755)
    desk(n).mkdir()
    for name in "a.txt", "b.png", "it's odd $(touch x).txt":
        (desk(n) / name).write_text(name)
    (desk(n) / "Box").mkdir()
    (desk(n) / ".secret").write_text("")
    for name, mode in ("Good", 0o755), ("Strange", 0o644):
        path = desk(n) / f"{name.lower()}.desktop"
        path.write_text(f"[Desktop Entry]\nType=Application\nName={name}\nExec=opened {name}\n")
        path.chmod(mode)


def ran(n, what):
    path = n.dir / "stubs"
    n.until(lambda: path.exists() and what in path.read_text().splitlines(), f"{what!r}, got {path.read_text() if path.exists() else ''}")


def icons(n):
    """name: middle of its picture, whether it is picked"""
    n.state()
    out = {}
    for key, value in n.raw.items():
        if key.startswith("icon"):
            x, y, w, h, sign, *name = value
            out[" ".join(name)] = (int(x) + int(w) / 2, int(y) + min(30, int(h) / 2), sign == "*")
    return out


def at(n, name):
    n.until(lambda: name in icons(n), f"{name}, there is {list(icons(n))}")
    return icons(n)[name][:2]


def picked(n):
    return sorted(name for name, (*_, on) in icons(n).items() if on)


def lines(n):
    return [text for *_, text in n.menu()]


def line(n, text):
    n.until(lambda: any(text in l for l in lines(n)), f"a line with {text!r}, there is {lines(n)}")
    x, y, _ = next(l for l in n.menu() if text in l[2])
    n.click(x, y)


def closed(n):
    n.until(lambda: not lines(n), f"the menu to close, there is {lines(n)}")


def twice(n, name):
    n.click(*at(n, name)), n.click(*at(n, name))


def test_opening(n):
    at(n, "a.txt")
    assert list(icons(n)) == ["Home", "Trash", "Box", "a.txt", "b.png", "Good", "it's odd $(touch x).txt", "Strange"], icons(n)
    # one click only picks it
    n.click(*at(n, "a.txt"))
    time.sleep(.5)
    assert picked(n) == ["a.txt"] and "xdg-open" not in ((n.dir / "stubs").read_text() if (n.dir / "stubs").exists() else "")
    twice(n, "a.txt"), ran(n, f"xdg-open {desk(n)}/a.txt")
    twice(n, "it's odd $(touch x).txt"), ran(n, f"xdg-open {desk(n)}/it's odd $(touch x).txt")
    twice(n, "Box"), ran(n, f"files {desk(n)}/Box")
    twice(n, "Home"), ran(n, f"files {n.dir}/home")
    twice(n, "Trash"), ran(n, "files trash:///")
    twice(n, "Good"), ran(n, "opened Good")
    # one nobody knows asks first
    twice(n, "Strange")
    line(n, "I know it")
    n.until(lambda: os.access(desk(n) / "strange.desktop", os.X_OK), "the permission")
    time.sleep(1.2)
    assert "opened Strange" not in (n.dir / "stubs").read_text()
    twice(n, "Strange"), ran(n, "opened Strange")
    n.msg("do", "set icons_open single")
    time.sleep(.2)
    n.click(*at(n, "b.png")), ran(n, f"xdg-open {desk(n)}/b.png")


def test_dragging(n):
    x, y = at(n, "a.txt")
    n.drag((x, y), (900, 500))
    n.until(lambda: at(n, "a.txt")[0] > 800, "it to move")
    there = at(n, "a.txt")
    # onto another one: the nearest free place, and nothing is lost
    n.drag(at(n, "b.png"), there)
    n.until(lambda: at(n, "b.png")[0] > 600, "it to move")
    assert at(n, "b.png") != there and at(n, "a.txt") == there
    # into a folder
    n.drag(there, at(n, "Box"))
    n.until(lambda: (desk(n) / "Box/a.txt").exists(), "it in the folder")
    n.until(lambda: "a.txt" not in icons(n), "it to go")
    # its place waits for it
    (desk(n) / "Box/a.txt").rename(desk(n) / "a.txt")
    n.until(lambda: "a.txt" in icons(n), "it to come back")
    assert at(n, "a.txt") == there
    kept = n.dir / "home/.local/state/runewm/icons"
    n.until(lambda: kept.exists() and "a.txt" in kept.read_text(), "the places to be saved")
    # two at once, and both of them stay together
    n.click(*at(n, "a.txt"))
    n.msg("key", KEYS["ctrl"], 1), n.click(*at(n, "b.png")), n.msg("key", KEYS["ctrl"], 0)
    assert picked(n) == ["a.txt", "b.png"]
    a, b = at(n, "a.txt"), at(n, "b.png")
    n.drag(a, (a[0] + 280, a[1] - 260))
    n.until(lambda: at(n, "a.txt") != a, "them to move")
    a2, b2 = at(n, "a.txt"), at(n, "b.png")
    assert (a2[0] - a[0], a2[1] - a[1]) == (b2[0] - b[0], b2[1] - b[1]), (a, a2, b, b2)
    # an app opens what is dropped on it, one that nobody knows doesn't
    n.click(1500, 900)
    n.drag(at(n, "a.txt"), at(n, "Good")), ran(n, f"opened Good {desk(n)}/a.txt")
    n.drag(at(n, "a.txt"), at(n, "Strange"))
    n.until(lambda: at(n, "a.txt") != a2, "it to move instead")
    # a sorted desktop keeps them in line, until one is dragged
    n.msg("do", "set icons_order name")
    n.until(lambda: at(n, "a.txt")[0] < 200, "them in order")
    n.drag(at(n, "Home"), (900, 700))
    n.until(lambda: n.msg("get", "icons_order").strip() == "own", "my own order")
    n.until(lambda: at(n, "Home")[0] > 800, "home there")


def test_trash_and_keys(n):
    n.click(*at(n, "a.txt"))
    n.keys("down")
    n.until(lambda: picked(n) == ["b.png"], "the next one")
    n.keys("up")
    n.keys("enter"), ran(n, f"xdg-open {desk(n)}/a.txt")
    n.keys("delete")
    n.until(lambda: not (desk(n) / "a.txt").exists() and "a.txt" not in icons(n), "it to go")
    trash = n.dir / "home/.local/share/Trash/files"
    assert (trash / "a.txt").read_text() == "a.txt"
    n.drag(at(n, "b.png"), at(n, "Trash"))
    n.until(lambda: (trash / "b.png").exists(), "the other one, too")
    # home and the trash can't be thrown away
    n.drag(at(n, "Home"), at(n, "Trash"))
    n.click(*at(n, "Home")), n.keys("delete")
    time.sleep(.3)
    assert (n.dir / "home").exists() and "Home" in icons(n)
    n.click(*at(n, "Trash"), RIGHT)
    line(n, "Empty the trash")
    assert (trash / "a.txt").exists()
    line(n, "Empty the trash")
    n.until(lambda: not list(trash.iterdir()), "it to be empty")
    # a window has the keyboard: nothing on the desktop hears it
    n.msg("do", "set window_mode free")
    n.click(*at(n, "Good"))
    n.app("w"), n.settle()
    n.keys("delete")
    time.sleep(.4)
    assert (desk(n) / "good.desktop").exists()


def test_renaming(n):
    n.click(*at(n, "a.txt"), RIGHT)
    line(n, "Rename")
    n.until(lambda: any("Name a.txt" in l for l in lines(n)), "the old name")
    for _ in "a.txt":
        n.keys("backspace")
    for c in "new":
        n.keys(c)
    n.keys("enter")
    n.until(lambda: (desk(n) / "new").exists(), "the new name")
    n.until(lambda: "new" in icons(n), "it on the desktop")
    # not over another one
    n.click(*at(n, "new")), n.keys("f2")
    n.until(lambda: any("Name new" in l for l in lines(n)), "the line")
    for _ in "new":
        n.keys("backspace")
    for c in "b.png":
        n.keys("dot" if c == "." else c)
    n.keys("enter")
    n.until(lambda: "already" in n.msg("state"), "a word about it")
    assert (desk(n) / "new").exists() and (desk(n) / "b.png").read_text() == "b.png"
    # what is made new asks for its name at once
    n.click(1500, 900, RIGHT)
    line(n, "New folder")
    n.until(lambda: any("Name New folder" in l for l in lines(n)), "the line")
    n.keys("x"), n.keys("enter")
    n.until(lambda: (desk(n) / "New folderx").is_dir(), "the folder")


def test_picking(n):
    at(n, "Strange")
    n.go(1000, 1000), n.msg("button", 0x110, 1), n.go(500, 500), n.go(5, 45)
    assert len(picked(n)) == 8, picked(n)
    n.go(5, 700)
    assert 0 < len(picked(n)) < 8, picked(n)
    n.msg("button", 0x110, 0)
    n.click(*at(n, picked(n)[0]), RIGHT)
    line(n, "Move to the trash")
    n.until(lambda: len(icons(n)) < 8, "them to go")
    # a click beside them all lets go
    n.click(*at(n, "Home"))
    assert picked(n) == ["Home"]
    n.click(1500, 900)
    assert picked(n) == []


def test_behind_windows(n):
    """under tiles there is nothing, under free windows the icons can still be used"""
    where = at(n, "a.txt")
    n.app("w"), n.settle()
    n.until(lambda: not icons(n), "the icons to go")
    n.click(*where)
    assert n.wm.poll() is None
    n.msg("do", "set window_mode free")
    n.until(lambda: icons(n), "the icons")
    n.msg("do", "close")
    n.until(lambda: not n.state(), "it to close")
    at(n, "a.txt")


def test_app_from_the_list(n):
    n.click(*n.bar("apps"))
    for c in "one":
        n.keys(c)
    n.until(lambda: any("Harmless One" in l for l in lines(n)), "the app")
    x, y, _ = next(l for l in n.menu() if "Harmless One" in l[2])
    n.click(x, y, RIGHT)
    at(n, "Harmless One")
    assert os.access(desk(n) / "One.desktop", os.X_OK)
    twice(n, "Harmless One")
    n.wait_win("One")


def test_widgets(n):
    where = lambda name: [int(v) for v in n.raw[f"widget-{name}"]] if n.state() is not None and f"widget-{name}" in n.raw else None
    n.click(1500, 900, RIGHT)
    line(n, "Widgets"), line(n, "Clock")
    n.until(lambda: where("clock"), "the clock")
    assert "widget_clock = top" in config(n).read_text().splitlines()
    line(n, "Music")
    n.until(lambda: where("music"), "the music")
    n.keys("esc"), closed(n)
    x, y, w, h = map(int, n.raw["widget-button1"])
    n.click(x + w / 2, y + h / 2)
    n.until(lambda: "playpause" in n.asked(), "the music to pause")
    # dragged somewhere, it stays there, and a restart would find it there
    x, y, w, h = where("clock")
    n.drag((x + 10, y + 10), (700, 600))
    n.until(lambda: where("clock")[:2] != [x, y], "it to move")
    n.still()
    new = where("clock")
    assert abs(new[0] - 690) <= 2 and abs(new[1] - 590) <= 2, new
    place = n.msg("get", "widget_clock").strip()
    assert "," in place and f"widget_clock = {place}" in config(n).read_text(), place
    # close to a corner is the corner
    n.drag((new[0] + 10, new[1] + 10), (1900, 1070))
    n.until(lambda: n.msg("get", "widget_clock").strip() == "bottomright", "the corner")
    # locked, it doesn't move
    n.msg("do", "set widget_fixed on")
    time.sleep(.3)
    x, y, *_ = where("clock")
    n.drag((x + 10, y + 10), (700, 600))
    time.sleep(.3)
    assert where("clock")[:2] == [x, y]
    n.click(x + 10, y + 10, RIGHT)
    line(n, "Take it away")
    n.until(lambda: not where("clock"), "it to go")


def test_own_widget(n):
    n.until(lambda: n.state() is not None and "widget-own0" in n.raw, "the widget")
    first = n.raw["widget-own0"]
    # it was as small as what it said, and grows with it
    n.until(lambda: n.state() is not None and int(n.raw["widget-own0"][3]) > int(first[3]), "more lines")
    x, y, *_ = map(int, n.raw["widget-own0"])
    n.click(x + 5, y + 5), ran(n, "opened it")
    n.drag((x + 5, y + 5), (5, 1000))
    n.until(lambda: any(l.startswith("widget = grow bottomleft 1 echo") for l in config(n).read_text().splitlines()), config(n).read_text())
    n.click(1500, 900, RIGHT)
    line(n, "Widgets"), line(n, "grow")
    n.until(lambda: n.state() is not None and "widget-own0" not in n.raw, "it to go")
    assert "widget_click = grow opened it" in config(n).read_text()


def test_corners(n):
    n.app("w"), n.settle()
    n.go(900, 500), n.go(0, 0)
    n.until(lambda: any(l.startswith(">") for l in lines(n)), "the apps")
    # staying there does nothing more
    n.go(0, 0)
    assert lines(n)
    n.keys("esc"), closed(n)
    n.go(900, 500)
    n.msg("do", "fullscreen"), n.settle()
    n.go(0, 0)
    time.sleep(.2)
    assert not lines(n), "not over a game"


def test_wallpapers_take_turns(n):
    folder = n.dir / "home/walls"
    folder.mkdir()
    for name in "1.txt", "2.txt", "3.doc":
        (folder / name).write_text(name)
    now = lambda: n.msg("get", "wallpaper").strip().rsplit("/", 1)[-1]
    n.msg("do", "set wallpaper_folder ~/walls")
    for name in "1.txt", "2.txt", "1.txt":
        n.until(lambda: n.msg("get", "wallpaper_folder").strip() == "~/walls", "the folder")
        n.msg("do", "wallpaper")
        n.until(lambda: now() == name, name)
    # at night another one is on, but the day goes on from its own
    n.msg("do", "set night_wallpaper stars"), n.msg("do", "set night_hours 00:00-23:59")
    for name in "2.txt", "1.txt":
        n.msg("do", "wallpaper")
        n.until(lambda: now() == name, name)


def test_folder_comes_and_goes(n):
    """many files, none at all, and names nobody expects"""
    at(n, "a.txt")
    subprocess.run(["rm", "-r", desk(n)], check=True)
    n.until(lambda: list(icons(n)) == ["Home", "Trash"], "them to go")
    desk(n).mkdir()
    for i in range(400):
        (desk(n) / f"file {i:03}").write_text("")
    os.mkfifo(desk(n) / "pipe"), os.symlink("/nowhere", desk(n) / "broken"), os.symlink(desk(n), desk(n) / "round")
    open(os.fsencode(desk(n)) + b"/bad \xff\xfe name\nin two lines", "w").close()
    (desk(n) / ("x" * 250)).write_text("")
    n.until(lambda: len(icons(n)) > 100, "many of them")
    n.msg("do", "set icons_look pictures")
    n.still()
    n.click(1000, 700)
    assert n.wm.poll() is None


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.nest = dict(config=NEW, before=before)
test_own_widget.nest["config"] += "widget = grow topleft 1 echo x >> ~/n; cat ~/n\nwidget_click = grow opened it\nicons_side = right\n"
test_corners.nest["config"] += "corner_topleft = apps\n"


def test_icons_your_way(n):
    for name in ["bb.txt", "c.txt", "a.md"]:
        (desk(n) / name).write_text(name[0] * 100 if name[0] == "a" else name)
    at(n, "a.md")
    do = lambda key, value: n.msg("do", "set", key, value)
    order = lambda: list(icons(n))
    grid = lambda: [icons(n)[name][:2] for name in order()]
    # wherever they are, a click on one picks that one
    def hits(why):
        n.still()
        for name in order():
            n.click(*icons(n)[name][:2])
            assert picked(n) == [name], (why, name, picked(n))
    do("icons_order", "name"), do("icons_folders_first", "off")
    n.until(lambda: order()[2] == "a.md", "the files between the folders")
    files = order()[2:]
    do("icons_reverse", "on")
    n.until(lambda: order() == ["Home", "Trash"] + files[::-1], f"them the other way round, not {order()}")
    do("icons_order", "size")
    n.until(lambda: order()[-1] == "a.md", "the biggest one last")
    do("icons_reverse", "off"), do("icons_order", "name")
    n.until(lambda: order() == ["Home", "Trash"] + files, "the usual order")
    # down, or side by side; from each corner
    assert grid()[0][0] == grid()[1][0] and grid()[0][1] < grid()[1][1]
    hits("at first")
    do("icons_rows", "on")
    assert grid()[0][1] == grid()[1][1] and grid()[0][0] < grid()[1][0]
    before = grid()[1][0] - grid()[0][0]
    do("icons_gap", "40")
    assert grid()[1][0] - grid()[0][0] == before + 40
    do("icons_bottom", "on"), do("icons_side", "right")
    assert grid()[0][0] > 1700 and grid()[0][1] > 900 and grid()[1][0] < grid()[0][0]
    hits("bottom right")
    do("icons_margin", "200"), do("icons_name_at", "beside"), do("icons_size", "24"), do("icons_name_lines", "1")
    assert 1400 < grid()[0][0] < 1720 and grid()[0][1] < 880
    hits("beside")
    # everything they can look like can be drawn, picked or not
    for key, values in [("icons_plate", "panel frame none"), ("icons_mark", "frame corners invert panel"), ("icons_look", "symbols letters"), ("icons_name_width", "4 40"),
                        ("icons_name_lines", "5"), ("icons_size", "256"), ("icons_colors", "#ff0000"), ("icons_endings", "off"), ("icons_names", "off on"), ("icons_name_shade", "off")]:
        for value in values.split():
            do(key, value)
            n.still()
    hits("big")
    # drawings of one's own, and what is said about a file that isn't there
    (n.dir / "home/art.txt").write_text("[.txt]\n████████\n████████\n████████\n████████\n")
    do("icons_look", "letters"), do("icons_size", "64"), do("icons_name_at", "below"), do("icons_name_width", "12"), do("icons_drawings", "~/art.txt")
    n.click(5, 1000), n.still()
    x, y = icons(n)["c.txt"][:2]
    red = lambda: sum(p[0] > 240 and p[1] < 20 for p in n.pixels(int(x) - 60, int(y) - 40, 120, 80)) / 9600
    n.until(lambda: red() > 0.3, "my drawing")
    do("icons_drawings", "~/nothing.txt")
    n.until(lambda: "read your drawings" in n.msg("state"), "a word about it")
    n.until(lambda: red() < 0.2, "the usual drawing")


def test_icons_arrive(n):
    n.msg("do", "set", "animations", "on")
    at(n, "a.txt")
    for how in "wave", "drop", "fade", "off":
        n.msg("do", "set", "icons_arrive", how)
        n.app("in front")
        n.until(lambda: not icons(n), "them to go")
        n.msg("do", "close")
        # they can be used before the last one has come
        n.until(lambda: "a.txt" in icons(n), "them to come")
        n.click(*icons(n)["a.txt"][:2])
        assert picked(n) == ["a.txt"], how
        n.still()


for test in test_icons_your_way, test_icons_arrive:
    test.nest = dict(config=NEW, before=before)


def test_widgets_your_way(n):
    do = lambda key, value: n.msg("do", "set", key, value)
    def widgets():
        n.state()
        return {k.removeprefix("widget-"): tuple(map(int, v[:4])) for k, v in n.raw.items() if k.startswith("widget-") and not k.startswith("widget-button")}
    names = ["clock", "calendar", "system", "music", "notes", "picture", "rune", "pc", "graph", "countdown"]
    for name, place in zip(names, ["top", "topright", "topright", "bottomright", "right", "left", "topleft", "bottomleft", "bottom", "middle"]):
        do(f"widget_{name}", place)
    n.until(lambda: sorted(widgets()) == sorted(names), "all of them")
    # each can be as big as one wants, and all together
    small = widgets()["rune"]
    do("widget_rune_zoom", "2")
    n.until(lambda: abs(widgets()["rune"][2] - 2 * small[2]) <= 2, "a big rune")
    do("widget_size", "0.5")
    n.until(lambda: abs(widgets()["rune"][2] - small[2]) <= 2 and abs(widgets()["rune"][3] - small[3]) <= 2, "the usual size again")
    # small ones have room, so nobody is in front of anybody
    all = list(widgets().values())
    apart = lambda a, b: a[0] + a[2] <= b[0] or b[0] + b[2] <= a[0] or a[1] + a[3] <= b[1] or b[1] + b[3] <= a[1]
    assert all and [(a, b) for i, a in enumerate(all) for b in all[:i] if not apart(a, b)] == [], widgets()
    # the buttons are where they are painted, however big it is
    for size in "0.5", "1", "1.75":
        do("widget_size", size)
        n.still()
        mx, my, mw, mh = widgets()["music"]
        spots = [tuple(map(int, v[:4])) for k, v in n.raw.items() if k.startswith("widget-button")]
        inside = [b for b in spots if mx <= b[0] and b[0] + b[2] <= mx + mw and my <= b[1] and b[1] + b[3] <= my + mh + 8]
        assert len(inside) == 3, (size, inside, widgets()["music"])
    # margins, and whatever they can look like
    do("widget_size", "1"), do("widget_margin", "100")
    n.until(lambda: widgets()["rune"][0] == 100, "more space to the edge")
    for key, values in [("widget_frame", "panel none frame"), ("widget_titles", "off on"), ("widget_clock_style", "hands binary runes lines"), ("widget_graph_of", "memory download upload"),
                        ("widget_pc_logo", "off"), ("widget_rune_letter", "ᛃ"), ("widget_gap", "0 200"), ("frame", "retro double")]:
        for value in values.split():
            do(key, value)
            n.still()
            assert sorted(widgets()) == sorted(names), (key, value)
    do("widget_colors", "#ff0000")
    n.still()
    x, y, w, h = widgets()["rune"]
    n.until(lambda: any(p[0] > 200 and p[1] < 40 and p[2] < 40 for p in n.pixels(x + 20, y + 20, w - 40, h - 60)), "a red rune", 4)
    # a day that is none is not taken
    n.msg("do", "set", "widget_countdown_to", "13-41", check=False)
    assert n.msg("get", "widget_countdown_to").strip() == "01-01"


test_widgets_your_way.nest = dict(config=NEW, before=before)


def test_icons_go_with_their_workspace(n):
    """where workspaces turn into each other, the letters bring the icons and take them, like the windows"""
    bare = (0x0b, 0x0e, 0x14)
    look = lambda: n.pixels(20, 60, 110, 90)
    n.app("one", "--color", "#406080")
    n.still()
    window = look()
    n.keys("super", "2")
    n.still()
    there = look()
    icon = [i for i, p in enumerate(there) if max(abs(a - b) for a, b in zip(p, bare)) > 40]
    assert icon, "an icon in the end"
    left = lambda now: sum(now[i] == there[i] for i in icon) / len(icon)
    n.keys("super", "1")
    early = left(look())
    assert early > .9, f"only {early:.2f} of the icon is left, and the letters have just begun"
    n.still()
    assert look() == window, "and then it is behind the window"
    n.keys("super", "2")
    assert look() == window, "the letters haven't come this far"
    n.still()
    assert look() == there


test_icons_go_with_their_workspace.nest = dict(config="start =\nsnow = off\nwallpaper = plain\nswitch = runes\nspeed = 0.15\nclock = x\n")
