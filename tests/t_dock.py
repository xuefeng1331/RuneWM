"""The dock: the apps you need, along one side of the screen."""

import subprocess
import time
from pathlib import Path

from nest import MIDDLE, RIGHT, ROOT, Nest

ON = "start =\nsnow = off\nanimations = off\ndock = on\nterminal = alpha\nfiles = beta\nbrowser = nobrowser\n"
W, H = 1920, 1080


def apps(n):
    """apps that open a window with a name of its own; one of them never does"""
    for name in ("alpha", "beta", "gamma"):
        (n.dir / f"bin/{name}").write_text(f'#!/bin/sh\nexec /usr/bin/python3 {ROOT}/tests/client.py {name} --id {name} "$@"\n')
        (n.dir / f"bin/{name}").chmod(0o755)
        (n.dir / f"share/applications/org.runes.{name}.desktop").write_text(
            f"[Desktop Entry]\nType=Application\nName=App {name}\nExec={name}\nStartupWMClass={name}\nActions=red;\n\n"
            f"[Desktop Action red]\nName=A red one\nExec={name} --color=#ff0000\n")
    (n.dir / "share/applications/never.desktop").write_text("[Desktop Entry]\nType=Application\nName=Never\nExec=true\n")


class Thing:
    def __init__(self, line):
        words = line.split(" ", 6)
        self.x, self.y, self.w, self.h, self.open = map(int, words[1:6])
        self.name = words[6]
        self.middle = self.x + self.w // 2, self.y + self.h // 2


def things(n):
    return [Thing(l) for l in n.msg("state").splitlines() if l.startswith("dock-thing ")]


def names(n):
    return [t.name for t in things(n)]


def thing(n, name):
    return n.until(lambda: next((t for t in things(n) if t.name == name), None), f"{name} in the dock")


def zone(n):
    line = next((l for l in n.msg("state").splitlines() if l.startswith("dock ")), None)
    return line and tuple(map(int, line.split()[1:]))


def ready(n):
    """the names are only right once the list of apps is there"""
    n.until(lambda: "App alpha" in names(n), "the apps in the dock")
    n.still()


def windows(n):
    return [w for w in n.state() if w.title in ("alpha", "beta", "gamma")]


def calm(n):
    """the mouse is elsewhere, so nothing is bigger than usual"""
    n.go(900, 300)
    n.still()


def front(n):
    wins = n.state()
    return next((w for w in wins if w.id == n.focus), None)


def written(n, key):
    text = (n.dir / "home/.config/runewm/config").read_text()
    return [l.split("=", 1)[1].strip() for l in text.splitlines() if l.split("=")[0].strip() == key]


def test_clicks(n):
    ready(n)
    assert names(n) == ["Apps", "App alpha", "App beta", "nobrowser", "Trash"], names(n)
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: thing(n, "App alpha").open == 1, "its window")
    n.click(*thing(n, "App beta").middle)
    n.until(lambda: thing(n, "App beta").open == 1, "the window of the other one")
    one, two = n.win("^alpha$"), n.win("^beta$")
    n.until(lambda: front(n).id == two.id, "the new one in front")
    # brings the other one to the front, and doesn't start it again
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: front(n).id == one.id, "the first one in front")
    assert len(windows(n)) == 2
    # another one with the middle button, and then from one to the next
    n.click(*thing(n, "App alpha").middle, MIDDLE)
    n.until(lambda: thing(n, "App alpha").open == 2, "a second window")
    n.until(lambda: (w := front(n)) and w.title == "alpha" and w.id != one.id, "the second one in front")
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: front(n).id == one.id, "the first one again")
    # the wheel, too
    n.go(*thing(n, "App alpha").middle)
    n.msg("axis", 1)
    n.until(lambda: front(n).id not in (one.id, two.id), "the second one by wheel")
    n.click(*thing(n, "Apps").middle)
    n.until(lambda: n.menu(), "the app menu")


test_clicks.nest = dict(config=ON, before=apps)


def test_hides_its_windows(n):
    ready(n)
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: front(n), "its window")
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: "minimized" in n.win("^alpha$").flags, "the window hidden")
    assert thing(n, "App alpha").open == 1
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: "minimized" not in n.win("^alpha$").flags, "the window back")


test_hides_its_windows.nest = dict(config=ON + "dock_again = hide\n", before=apps)


def test_menu(n):
    ready(n)
    app = lambda: thing(n, "App alpha").middle
    n.click(*app(), RIGHT)
    n.until(lambda: n.menu(), "its menu")
    assert [t for _, _, t in n.menu()] == ["App alpha", "* Open", "- A red one", "- Keep in the dock on", "- Dock settings"], n.menu()
    x, y, _ = next(m for m in n.menu() if "red" in m[2])
    n.click(x, y)
    n.until(lambda: thing(n, "App alpha").open == 1, "the red window")
    n.click(*app(), MIDDLE)
    n.until(lambda: thing(n, "App alpha").open == 2, "a second one")
    n.click(*app(), RIGHT)
    n.until(lambda: any("Close all 2" in t for _, _, t in n.menu()), "the menu with windows")
    x, y, _ = next(m for m in n.menu() if "Keep" in m[2])
    n.click(x, y)
    n.until(lambda: written(n, "dock_items") == ["menu, files, browser, open, trash"], "the config without it")
    # it is open, so it is still there, but further to the right
    n.until(lambda: names(n) == ["Apps", "App beta", "nobrowser", "App alpha", "Trash"], "its new place")
    n.still()
    n.click(*app(), RIGHT)
    n.until(lambda: n.menu(), "the menu again")
    x, y, _ = next(m for m in n.menu() if "Close all" in m[2])
    n.click(x, y)
    n.until(lambda: names(n) == ["Apps", "App beta", "nobrowser", "Trash"], "it to be gone")
    # an empty part opens its settings; between two icons there is one
    n.still()
    a, b = things(n)[0], things(n)[1]
    n.click((a.x + a.w + b.x) // 2, a.middle[1], RIGHT)
    n.until(lambda: "button0" in n.msg("state"), "the settings")
    n.until(lambda: any("Grow under the mouse" in l for l in n.msg("state").splitlines()), "the page of the dock")


test_menu.nest = dict(config=ON, before=apps)


def test_moving_things(n):
    ready(n)
    trash, one = thing(n, "Trash"), thing(n, "App alpha")
    n.drag(trash.middle, (one.x - 2, one.middle[1]))
    n.until(lambda: written(n, "dock_items") == ["menu, trash, terminal, files, browser, open"], "the new order in the config")
    n.until(lambda: names(n) == ["Apps", "Trash", "App alpha", "App beta", "nobrowser"], "the new order")
    calm(n)
    # a click that shakes a little is a click
    one = thing(n, "App alpha")
    n.drag(one.middle, (one.middle[0] + 3, one.middle[1]))
    n.until(lambda: thing(n, "App alpha").open == 1, "its window")
    # Escape leaves everything as it was
    before = written(n, "dock_items")
    calm(n)
    n.go(*thing(n, "App beta").middle)
    n.msg("button", 272, 1)
    n.go(900, 400)
    n.until(lambda: "dock-says Let go to take it out" in n.msg("state"), "what would happen")
    n.keys("esc")
    n.msg("button", 272, 0)
    time.sleep(.3)
    assert written(n, "dock_items") == before and "App beta" in names(n) and len(windows(n)) == 1
    # out of it
    calm(n)
    n.drag(thing(n, "App beta").middle, (900, 400))
    n.until(lambda: written(n, "dock_items") == ["menu, trash, terminal, browser, open"], "the config without it")
    n.until(lambda: "App beta" not in names(n), "it to be gone")
    # what is only open can be kept by moving it
    n.app("gamma", "--id", "gamma")
    n.until(lambda: "App gamma" in names(n), "the open app")
    calm(n)
    n.drag(thing(n, "App gamma").middle, (thing(n, "Trash").x - 2, thing(n, "Trash").middle[1]))
    n.until(lambda: written(n, "dock_items") == ["menu, App gamma, trash, terminal, browser, open"], "the open one to be kept")
    # nothing in it is no reason to fall over
    n.msg("do", "set dock_items ")
    n.until(lambda: names(n) == ["App alpha", "App gamma"] or names(n) == ["App gamma", "App alpha"], "only what is open")


test_moving_things.nest = dict(config=ON, before=apps)


def test_every_side(n):
    ready(n)
    n.app("wide")
    for side in ("bottom", "left", "right", "top"):
        for align in ("start", "middle", "end"):
            n.msg("do", f"set dock_at {side} then set dock_align {align}")
            n.until(lambda: written(n, "dock_at")[-1:] == [side] and written(n, "dock_align")[-1:] == [align], "the config")
            calm(n)
            x, y, w, h = zone(n)
            assert x >= 0 and y >= 0 and x + w <= W and y + h <= H, (side, align, zone(n))
            assert (w > h) == (side in ("bottom", "top")), (side, zone(n))
            on = {"bottom": y + h == H, "top": y < 80, "left": x == 0, "right": x + w == W}
            assert on[side], (side, align, zone(n))
            # the window has the rest
            ax, ay, aw, ah = n.win("^wide$").area
            assert {"bottom": ay + ah <= y, "top": ay >= y + h, "left": ax >= x + w, "right": ax + aw <= x}[side], (side, zone(n), (ax, ay, aw, ah))
            for t in things(n):
                assert x <= t.x and y <= t.y and t.x + t.w <= x + w and t.y + t.h <= y + h, (side, align, t.name)
            # the menu is beside it
            n.click(*thing(n, "App alpha").middle, RIGHT)
            n.until(lambda: n.menu(), "its menu")
            mx, my, mw, mh = map(int, next(l for l in n.msg("state").splitlines() if l.startswith("menu ")).split()[-4:])
            assert mx + mw <= x or mx >= x + w or my + mh <= y or my >= y + h, (side, align, (mx, my, mw, mh), zone(n))
            assert mx >= 0 and my >= 0 and mx + mw <= W and my + mh <= H
            n.keys("esc")
            n.until(lambda: not n.menu(), "the menu to go")


test_every_side.nest = dict(config=ON, before=apps)


def test_hiding(n):
    ready(n)
    n.go(900, 300)
    n.msg("do", "set dock_hide always")
    n.until(lambda: not zone(n), "it to go")
    # nothing there reacts to the mouse
    n.app("under")
    assert (lambda a: a[1] + a[3])(n.win("^under$").area) > H - 20, "a hidden dock takes no room"
    n.go(960, H - 1)
    n.until(lambda: zone(n), "it to come back")
    n.go(960, H - 30)
    time.sleep(.6)
    assert zone(n), "it stays while the mouse is on it"
    n.go(900, 300)
    time.sleep(.1)
    assert zone(n), "it waits a moment"
    n.until(lambda: not zone(n), "it to go again")
    # its menu holds it
    n.go(960, H - 1)
    n.until(lambda: zone(n), "it to come back")
    n.still()
    n.click(*thing(n, "App alpha").middle, RIGHT)
    n.until(lambda: n.menu(), "its menu")
    n.go(900, 300)
    time.sleep(.7)
    assert zone(n), "it stays while its menu is open"
    n.keys("esc")
    n.until(lambda: not zone(n), "it to go with the menu")
    # a shortcut brings it, and takes it away
    n.msg("do", "dock")
    n.until(lambda: zone(n), "it to come by shortcut")
    time.sleep(.6)
    assert zone(n), "it stays until it is told to go"
    n.msg("do", "dock")
    n.until(lambda: not zone(n), "it to go by shortcut")
    # only when a window needs the room
    n.msg("do", "set dock_hide windows")
    time.sleep(.5)
    assert not zone(n), "the window is there"
    n.msg("do", "minimize")
    n.until(lambda: zone(n), "it to come back without a window")


test_hiding.nest = dict(config=ON, before=apps)


def test_keys_and_fullscreen(n):
    ready(n)
    n.keys("super", "ctrl", "2")
    n.until(lambda: thing(n, "App alpha").open == 1, "the second thing by key")
    n.keys("super", "ctrl", "9")  # there is none
    n.msg("do", "dock 1")
    n.until(lambda: n.menu(), "the app menu by key")
    n.keys("esc")
    n.until(lambda: not n.menu(), "it to go")
    n.msg("do", "fullscreen")
    n.until(lambda: "fullscreen" in n.win("^alpha$").flags, "fullscreen")
    n.click(*thing(n, "App beta").middle) if zone(n) else n.click(W // 2, H - 30)
    time.sleep(.5)
    assert len(windows(n)) == 1, "nobody can press what is behind a fullscreen window"
    n.msg("do", "fullscreen")
    n.msg("do", "set dock off")
    n.until(lambda: not zone(n), "it to go")
    n.msg("do", "dock 2")
    n.until(lambda: "The dock is off" in n.msg("state"), "a word about it")
    n.msg("do", "set dock on")
    ready(n)


test_keys_and_fullscreen.nest = dict(config=ON, before=apps)


def test_many(n):
    ready(n)
    for i in range(14):
        n.app(f"w{i}", "--id", f"some.app{i}")
    n.until(lambda: len(things(n)) == 19, "all of them")
    n.msg("do", "set dock_size 128")
    n.until(lambda: written(n, "dock_size") == ["128"], "the size")
    for side in ("bottom", "left"):
        n.msg("do", f"set dock_at {side}")
        n.still()
        n.until(lambda: (zone(n)[3] > zone(n)[2]) == (side == "left"), "the other side")
        x, y, w, h = zone(n)
        assert x >= 0 and y >= 0 and x + w <= W and y + h <= H, (side, zone(n))
        a = things(n)
        gap = [(q.x - p.x - p.w if side == "bottom" else q.y - p.y - p.h) for p, q in zip(a, a[1:])]
        assert min(gap) >= 0 and min(t.w for t in a) >= 12, (gap, [(t.w, t.h) for t in a])


test_many.nest = dict(config=ON + "dock_grow = 100\n", before=apps)


def test_growing(n):
    ready(n)
    still = {t.name: (t.x, t.w) for t in things(n)}
    x, y, w, h = zone(n)
    mid = things(n)[1].middle[1]
    for px in range(x + 10, x + w - 10, 9):
        n.go(px, mid)
        n.still()
        now = things(n)
        under = lambda all_: next((k for k, (a, b) in all_.items() if a <= px < a + b), None)
        was, is_ = under(still), under({t.name: (t.x, t.w) for t in now})
        assert was == is_, (px, was, is_)
        if was:
            big = next(t for t in now if t.name == was)
            assert big.w == max(t.w for t in now) and big.w > still[was][1], (px, was, big.w)
    n.go(900, 300)
    n.still()
    assert {t.name: (t.x, t.w) for t in things(n)} == still, "all as before"


test_growing.nest = dict(config=ON + "dock_grow = 200\n", before=apps)


def test_waiting_for_an_app(n):
    """it hops until the window is there, and gives up on one that never comes"""
    ready(n)
    n.click(*thing(n, "Never").middle)
    n.until(lambda: "moving true" in n.msg("state"), "it to hop")
    n.go(900, 300)
    n.until(lambda: "moving false" in n.msg("state"), "it to give up", 12)
    n.click(*thing(n, "App alpha").middle)
    n.until(lambda: thing(n, "App alpha").open == 1, "the window")
    n.go(900, 300)
    n.still(3)


test_waiting_for_an_app.nest = dict(config=ON.replace("animations = off\n", "") + "dock_items = Never, terminal, open\n", before=apps)


def test_numbers_and_strangers(n):
    ready(n)
    n.app("who", "--id", "com.example.Nobody")
    n.until(lambda: "com.example.Nobody" in names(n), "an app nobody knows")
    n.still()
    # it can't be kept, since nobody could start it
    n.click(*thing(n, "com.example.Nobody").middle, RIGHT)
    n.until(lambda: n.menu(), "its menu")
    assert not any("Keep" in t or "New window" in t for _, _, t in n.menu()), n.menu()
    n.keys("esc")
    n.until(lambda: not n.menu(), "it to go")
    # what nobody has seen makes the icon look different
    t = thing(n, "App beta")
    before = n.pixels(t.x, t.y, t.w, 16)
    subprocess.run(["/usr/bin/notify-send", "-a", "App beta", "-t", "100", "Hello"], env=n.env, check=True)
    n.until(lambda: n.pixels(t.x, t.y, t.w, 16) != before, "the number on it")
    # a new app is known once the app menu was open
    (n.dir / "share/applications/late.desktop").write_text("[Desktop Entry]\nType=Application\nName=Late One\nExec=true\n")
    n.msg("do", "set dock_items Late One, terminal, network, nonsense")
    time.sleep(.3)
    assert "Late One" not in names(n)
    n.msg("do", "apps")
    n.until(lambda: n.menu(), "the app menu")
    n.keys("esc")
    n.until(lambda: "Late One" in names(n) and "nonsense" not in names(n), "the new app")


test_numbers_and_strangers.nest = dict(config=ON + "notes_time = 1\n", before=apps)


def test_mistakes(n):
    n.until(lambda: "it needs a name, letters" in n.msg("state"), "a word about the line that is wrong")
    for key, bad in (("dock_at", "under"), ("dock_size", "3"), ("dock_grow", "900")):
        n.msg("do", f"set {key} {bad}", check=False)
        time.sleep(.2)
        assert written(n, key) == [], (key, written(n, key))


test_mistakes.nest = dict(config=ON + "dock_icon = kitty\n", before=apps)


def drawn_apps(n):
    """the same apps, and one of them has a picture"""
    apps(n)
    (n.dir / "red.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect width="64" height="64" fill="#ff0000"/></svg>')
    with (n.dir / "share/applications/org.runes.alpha.desktop").open("r+") as f:
        text = f.read().replace("Type=Application\n", f"Type=Application\nIcon={n.dir}/red.svg\n", 1)
        f.seek(0), f.write(text)


def test_it_moves(n):
    """it comes and goes with the effect of the menus or one of its own, every time and not only the first one"""
    ready(n)
    calm(n)
    x, y, w, h = zone(n)
    place = (x, y, w, h)
    there = n.pixels(*place)

    def half(do):
        """whether there is something between all and nothing"""
        before = n.pixels(*place)
        do()
        time.sleep(.15)
        between = n.pixels(*place)
        n.still()
        return between not in (before, n.pixels(*place))
    for effect in ("runes", "slide", "pop"):
        n.msg("do", f"set dock_open {effect}"), n.msg("do", f"set dock_close {effect}"), n.still()
        for turn in range(2):
            assert half(lambda: n.msg("do", "set dock_hide always")), (effect, turn, "it goes")
            assert not zone(n)
            assert half(lambda: n.msg("do", "set dock_hide never")), (effect, turn, "it comes")
            assert n.pixels(*place) == there, (effect, turn, "the same as before")
    # turned off and on
    assert half(lambda: n.msg("do", "set dock off")) and not zone(n)
    assert half(lambda: n.msg("do", "set dock on")) and zone(n)
    # what is changed in the settings can be seen right away, the mark under an open app, too
    n.msg("do", "set animations off")
    n.msg("do", "dock 2")
    n.until(lambda: windows(n), "the app")
    calm(n)
    for key, value in (("dock_icons", "signs"), ("dock_icons", "pictures"), ("dock_icons", "runes"), ("dock_icons", "letters"), ("dock_look", "plain"), ("dock_marks", "off"), ("dock_icon", "Trash X #00ff00")):
        before = n.pixels(*place)
        config = n.dir / "home/.config/runewm/config"
        config.write_text(config.read_text() + f"\n{key} = {value}\n")
        n.until(lambda: n.pixels(*place) != before, f"{key} {value} to show")
        red = (255, 0, 0) in n.pixels(*place)
        assert red == (value == "pictures"), (key, value, "the picture of the app")


test_it_moves.nest = dict(config=ON.replace("animations = off", "animations = on\nspeed = 0.5\ndock_hide_after = 0\nwallpaper = plain"), before=drawn_apps)
