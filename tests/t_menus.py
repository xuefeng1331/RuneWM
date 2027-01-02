"""The menus in all their looks: the list of apps, the power menu and the list of windows."""
import os
import time

from t_overview import NEW, do

RIGHT = 0x111


def entry(n, name, more="", **fields):
    lines = "".join(f"{k}={v}\n" for k, v in ({"Exec": f"/usr/bin/touch {n.dir}/ran-{name.split()[0]}"} | fields).items())
    (n.dir / f"share/applications/{name.split()[0]}.desktop").write_text(f"[Desktop Entry]\nType=Application\nName={name}\n{lines}{more}")


def many(n):
    (n.dir / "share/applications").joinpath("One.desktop").unlink()
    (n.dir / "share/applications").joinpath("Two.desktop").unlink()
    (n.dir / "share/applications").joinpath("Three.desktop").unlink()
    icons = n.dir / "home/.local/share/icons/hicolor/scalable/apps"
    icons.mkdir(parents=True, exist_ok=True)
    (icons / "fox.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><circle cx="24" cy="24" r="24" fill="#ff8020"/></svg>')
    for name in "Alpha Bravo Charlie Delta Echo Foxtrot Golf Hotel India Juliett Kilo Lima".split():
        entry(n, name, Icon="fox" if name in "Alpha Echo Lima" else "no-such-icon", GenericName=f"The {name} app")
    entry(n, "Zulu", "[Desktop Action new]\nName=New Window\nExec=/usr/bin/touch %s/ran-new\n" % n.dir, Actions="new;broken;")


def names(n):
    """what can be chosen, and what is marked"""
    rows = [t for _, _, t in n.menu()[1:]]
    return [t[2:] for t in rows], next((t[2:] for t in rows if t.startswith("*")), None)


def ran(n, name):
    n.until((n.dir / f"ran-{name}").exists, f"{name} to start")


def typed(n, text):
    keys = {" ": ["space"], ">": ["shift", "dot"], "*": ["shift", "8"], "?": ["shift", "slash"], "+": ["shift", "equal"], "/": ["slash"], "-": ["minus"]}
    for c in text:
        n.keys(*keys.get(c, [c]))


def test_grid(n):
    do(n, "set apps_view grid"), do(n, "set apps_columns 5"), n.keys("super", "space"), n.still()
    all, marked = names(n)
    assert all == "Alpha Bravo Charlie Delta Echo Foxtrot Golf Hotel India Juliett Kilo Lima Zulu".split() and marked == "Alpha"
    # five beside each other
    rows = n.menu()[1:]
    assert len({y for _, y, _ in rows}) == 3 and len({x for x, _, _ in rows}) == 5
    for keys, is_there in (["right"], "Bravo"), (["down"], "Golf"), (["down"], "Lima"), (["down"], "Bravo"), (["up"], "Lima"), (["left"], "Kilo"), (["left"], "Juliett"), \
            (["down"], "Zulu"), (["right"], "Alpha"), (["left"], "Zulu"), (["up"], "Hotel"), (["up"], "Charlie"), (["up"], "Zulu"):
        for key in keys:
            n.keys(key)
        assert names(n)[1] == is_there, (keys, names(n)[1], is_there)
    # the mouse finds what it points at
    x, y, _ = next(r for r in n.menu() if r[2].endswith("Hotel"))
    n.go(x - 115, y), n.go(x, y)
    assert names(n)[1] == "Hotel", (x, y, n.menu())
    n.click(x, y), ran(n, "Hotel")
    # and typing goes on as in the list
    n.keys("super", "space"), typed(n, "ech"), n.still()
    assert names(n) == (["Echo"], "Echo")
    n.keys("enter"), ran(n, "Echo")


def test_order(n):
    for _ in range(2):
        n.keys("super", "space"), typed(n, "lima"), n.keys("enter"), ran(n, "Lima"), n.still()
    n.keys("super", "space"), typed(n, "kilo"), n.keys("enter"), ran(n, "Kilo"), n.still()
    look = lambda: (n.keys("super", "space"), n.still(), names(n)[0], n.keys("esc"), n.still())[2]
    assert look()[0] == "Alpha"
    do(n, "set apps_order often")
    assert look()[:3] == ["Lima", "Kilo", "Alpha"]
    do(n, "set apps_order last")
    assert look()[:3] in (["Kilo", "Lima", "Alpha"], ["Lima", "Kilo", "Alpha"])  # within one second they are the same
    do(n, "set apps_first zulu, golf"), do(n, "set apps_hidden alpha, india")
    all = look()
    assert all[:2] == ["Zulu", "Golf"] and "Alpha" not in all and "India" not in all
    # what an app can do besides
    do(n, "set apps_more on"), do(n, "set apps_notes on"), do(n, "set apps_order name")
    assert look()[:3] == ["Zulu", "Zulu: New Window", "Golf The Golf app"], look()
    n.keys("super", "space"), typed(n, "new win"), n.keys("enter"), ran(n, "new")


def test_typing(n):
    stubs = lambda: (n.dir / "stubs").read_text() if (n.dir / "stubs").exists() else ""
    n.keys("super", "space"), typed(n, "12*7"), n.still()
    assert names(n) == (["= 84 copy"], "= 84 copy"), n.menu()
    typed(n, "+"), n.still()
    # half a sum is nothing, and no app has that name either
    assert names(n) == ([], None)
    n.keys("enter")
    assert n.menu()
    n.keys("esc"), n.still()
    # a command
    n.keys("super", "space"), typed(n, ">"), n.still()
    assert names(n) == ([], None)
    typed(n, f"touch {n.dir}/ran-it".lower().replace("_", "")) if "_" not in str(n.dir) and str(n.dir).islower() else typed(n, "xdg-open here")
    n.keys("enter"), n.still()
    n.until(lambda: "xdg-open here" in stubs() or (n.dir / "ran-it").exists(), "the command to run")
    # the web only when nobody has that name, or when asked
    do(n, "set apps_web https://example.org/?q=")
    n.keys("super", "space"), typed(n, "golf"), n.still()
    assert names(n)[0] == ["Golf"]
    n.keys("esc"), n.still(), n.keys("super", "space"), typed(n, "a/b c"), n.still()
    assert names(n)[0] == ["a/b c search the web"]
    n.keys("enter")
    n.until(lambda: "xdg-open https://example.org/?q=a%2Fb%20c" in stubs(), "the browser")
    # many a word is a program, too, and Enter would start it
    n.keys("super", "space"), typed(n, "kill bill"), n.still()
    assert names(n)[0] == ["kill bill search the web", "kill bill run", "kill bill run in a terminal"]
    n.keys("esc"), n.still(), n.keys("super", "space"), typed(n, "?golf"), n.still()
    assert names(n)[0] == ["golf search the web"]
    n.keys("esc"), do(n, "set apps_sums off"), do(n, "set apps_commands off"), do(n, "set apps_web")
    for text in "1+1", ">ls", "?x":
        n.still(), n.keys("super", "space"), typed(n, text)
        assert names(n)[0] == [], text
        n.keys("esc")


def test_power(n):
    stubs = lambda: (n.dir / "stubs").read_text() if (n.dir / "stubs").exists() else ""
    # every press is a program that has to start, and on a busy PC that takes longer than the usual delay
    do(n, "set repeat_delay 2000")
    do(n, "set power_items lock suspend hibernate restart firmware shutdown"), do(n, "set power_ask on")
    do(n, "power"), n.still()
    assert names(n) == (["Lock", "Suspend", "Hibernate", "Restart", "Firmware", "Shut down"], "Lock")
    # by its first letter, and the next one with it
    n.keys("s")
    assert names(n)[1] == "Suspend"
    n.keys("s")
    assert names(n)[1] == "Shut down"
    # the first press asks, moving on takes it back
    n.keys("enter")
    assert names(n)[1] == "Sure?" and "systemctl" not in stubs()
    n.keys("left")
    assert names(n)[1] == "Firmware"
    n.keys("right")
    assert names(n)[1] == "Shut down"
    n.keys("enter"), n.keys("enter")
    n.until(lambda: "systemctl poweroff" in stubs(), "the second press to do it")
    # with the mouse, too
    do(n, "set power_view list"), n.still(), do(n, "power"), n.still()
    x, y, _ = next(r for r in n.menu() if r[2].endswith("Restart"))
    n.click(x, y)
    assert "reboot" not in stubs() and names(n)[1] == "Sure?"
    n.click(x, y), n.until(lambda: "systemctl reboot" in stubs(), "it to restart")
    # what is not dangerous needs one press
    n.still(), do(n, "power"), n.keys("h"), n.keys("enter")
    n.until(lambda: "systemctl hibernate" in stubs(), "it to sleep")
    # nonsense stays out
    do(n, "set power_items lock dance")
    assert n.msg("get", "power_items").strip().endswith("firmware shutdown")


def test_power_in_letters(n):
    """the icons of the power menu are typed, can be anything else, and nothing the user writes breaks it"""
    def look(*sets):
        for one in sets:
            do(n, "set " + one)
        do(n, "power"), n.still(), n.state()
        area = tuple(int(v) for v in n.raw["menu"][1:]) if n.menu() else None
        there, seen = [t for _, _, t in n.menu()], n.pixels(*area)
        n.keys("esc"), n.still()
        return there, seen, area
    seen = [look(f"power_look {kind}")[1] for kind in ("ascii", "lines", "runes", "symbols")]
    assert all(a != b for i, a in enumerate(seen) for b in seen[i + 1:]), "each kind looks different"
    # own names, one of them left out; the first letter of a name picks it
    there, _, _ = look("power_look ascii", "power_labels Hide, , Bye")
    assert [t.lstrip("*- ") for t in there if t][:4] == ["Hide", "Suspend", "Bye", "Restart"], there
    # own drawings: with spaces at the ends, very long, very wide, with nothing to see, with letters nobody has
    usual = look()[1]
    do(n, "set power_look own")
    for own in ['" .-. \\n | OO| \\n |==| "', "a" * 3000, "\\n" * 500, "x\\n" * 500, '"   "', "雪風", "\U0001f512", "%s{user}%n", "\\"]:
        there, seen, _ = look("power_lock " + own)
        assert len([t for t in there if t]) == 5 and seen != usual, own[:20]
    do(n, "set power_lock"), do(n, "set power_look ascii"), n.still()
    assert look()[1] == usual
    # lines of three, and a word above them that knows the user
    _, _, one = look()
    _, _, three = look("power_columns 3", "power_title See you, {user} {up} 100% %H")
    assert three[2] < one[2] and three[3] > one[3] * 1.5, (one, three)
    assert look("power_size 200", "power_columns 1")[2][3] <= 1080
    # letters instead of all symbols, and one of the user's own
    bell = n.bar("notifications")
    area = (bell[0] - 12, bell[1] - 12, 24, 24)
    n.still()
    first = n.pixels(*area)
    do(n, "set signs letters"), n.still()
    second = n.pixels(*area)
    with open(n.dir / "home/.config/runewm/config", "a") as f:
        f.write("sign = bell ♪\nsign = nonsense x\nsign = bell toolong\n")
    n.until(lambda: n.pixels(*area) not in (first, second), "the own sign")
    do(n, "set signs symbols"), n.still()
    assert n.pixels(*area) != first, "the own one stays"


def test_windows_as_pictures(n):
    do(n, "set windows_view pictures")
    n.app("red", "--color", "#c04040"), n.app("green", "--color", "#40c040"), do(n, "workspace 2"), n.app("blue", "--color", "#4060c0"), n.still()
    n.msg("key", 56, 1), n.keys("tab"), n.still()
    assert names(n)[1] == "green 1", n.menu()
    colours = [(0x40, 0x60, 0xc0), (0x40, 0xc0, 0x40), (0xc0, 0x40, 0x40)]
    spots = [(x, y - 20) for x, y, _ in n.menu()[1:]]
    n.go(5, 1000)
    n.until(lambda: [n.pixel(*s) for s in spots] == colours, f"all of them: {[n.pixel(*s) for s in spots]}")
    n.msg("key", 56, 0), n.still()
    n.state()
    assert n.ws == 1 and n.focus == n.window("green").id
    # only those that can be seen here
    do(n, "set windows_of workspace"), do(n, "windows"), n.still()
    assert len(n.menu()) == 3
    n.keys("esc"), n.still(), do(n, "workspace 5"), do(n, "windows"), n.still()
    assert names(n) == ([], None)
    n.keys("enter"), n.still()
    assert not n.menu()


def test_window_list_without_alt(n):
    """opened by a corner or by Super it waits, or goes when Super does"""
    ids = {t: n.app(t).id for t in ("a", "b", "c")}
    n.still(), do(n, "windows"), n.keys("down"), n.still()
    assert names(n)[1] == "a 1", n.menu()
    n.keys("enter"), n.still(), n.state()
    assert not n.menu() and n.focus == ids["a"]
    do(n, "set follow_mouse off")
    with open(n.dir / "home/.config/runewm/config", "a") as f:
        f.write("\nbind = super+w = windows\n")
    time.sleep(.3)
    n.msg("key", 125, 1), n.keys("w"), n.still()
    assert names(n)[1] == "c 1", n.menu()
    n.keys("tab")
    assert names(n)[1] == "b 1"
    n.msg("key", 125, 0), n.still(), n.state()
    assert not n.menu() and n.focus == ids["b"]


def test_places_and_sizes(n):
    n.app("one"), n.still()
    for bar in "top", "bottom", "left", "right", "off":
        do(n, "set bar", bar)
        for at in "middle", "top", "bottom", "left", "right", "button":
            do(n, "set apps_at", at), do(n, "set power_at", at)
            for what in "apps", "power":
                n.still(), do(n, what)
                x, y, w, h = map(int, n.raw_line("menu")[2:6])
                assert x >= 0 and y >= 0 and x + w <= 1920 and y + h <= 1080, (bar, at, what, x, y, w, h)
                if at in ("left", "right", "top", "bottom"):
                    assert {"left": x < 200, "right": x + w > 1720, "top": y < 200, "bottom": y + h > 880}[at], (bar, at, what, x, y, w, h)
                n.keys("esc")
    # as big as they can be asked for, on a small screen
    do(n, "set resolution 1280x720"), do(n, "set scale 2.5"), n.still()
    assert "screen 512 288" in n.msg("state"), n.msg("state")[:300]
    for sets in ["apps_view grid", "apps_width 3000", "apps_rows 40", "apps_icon_size 160", "apps_columns 12", "menu_row 80", "power_size 160", "windows_view pictures", "windows_size 800"], \
            ["apps_view list", "power_view list", "windows_view list", "windows_width 3000"], ["menu_row 22", "apps_columns 2", "apps_view grid", "apps_icon_size 24"]:
        for one in sets:
            do(n, "set", one)
        for what in "apps", "power", "windows":
            for icons in "runes", "signs", "pictures", "off":
                do(n, "set apps_icons", icons), n.still(), do(n, what), n.keys("down"), n.keys("right"), n.still()
                x, y, w, h = map(int, n.raw_line("menu")[2:6])
                assert x >= 0 and y >= 0 and x + w <= 512 and y + h <= 288, (sets, what, x, y, w, h)
                n.keys("esc")


def test_icons_come(n):
    do(n, "set apps_icons pictures"), n.keys("super", "space"), n.still()
    x, y, _ = n.menu()[1]
    left = int(n.raw_line("menu")[2])
    # the fox is orange, whatever was there before
    n.until(lambda: any(r > 200 and 60 < g < 190 and b < 90 for r, g, b in n.pixels(left, y - 12, 60, 24)), "the icon")
    kept = lambda: list((n.dir / "home/.cache/runewm/icons").glob("*"))
    assert len(kept()) == 1
    # closed before they are there
    do(n, "set apps_icon_size 100"), do(n, "set apps_view grid"), n.keys("esc"), n.still()
    n.keys("super", "space"), n.keys("esc"), n.keys("super", "space"), n.still(), time.sleep(.3), n.still()
    assert n.menu() and 1 <= len(kept()) <= 2


def drawings(n):
    """twelve apps with a drawing each, and a drawing program that must not be started for them"""
    many(n)
    icons = n.dir / "home/.local/share/icons/hicolor/scalable/apps"
    icons.mkdir(parents=True, exist_ok=True)
    for i, name in enumerate("Alpha Bravo Charlie Delta Echo Foxtrot Golf Hotel India Juliett Kilo Lima".split()):
        (icons / f"own{i}.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" fill="rgb(255,{i * 9},0)"/></svg>')
        entry(n, name, Icon=f"own{i}")
    (icons / "broken.svg").write_text("<svg")
    entry(n, "Zulu", Icon="broken")
    # the first in the PATH
    stub = next(p for p in n.env["PATH"].split(":") if str(n.dir) in p)
    (__import__("pathlib").Path(stub) / "inkscape").write_text(f'#!/bin/sh\necho inkscape >> {n.dir}/stubs\nexit 1\n')
    (__import__("pathlib").Path(stub) / "inkscape").chmod(0o755)


def test_drawings(n):
    do(n, "set apps_icons pictures"), n.keys("super", "space"), n.still()
    kept = lambda: len(list((n.dir / "home/.cache/runewm/icons").glob("*")))
    n.until(lambda: kept() == 12, f"all twelve")
    n.still()
    left = int(n.raw_line("menu")[2])
    for i, (_, y, text) in enumerate(n.menu()[1:9]):
        r, g, b = n.pixel(left + 30, y)
        assert r > 230 and abs(g - i * 9) < 8 and b < 8, (i, text, (r, g, b))
    # only for the one that is none
    calls = (n.dir / "stubs").read_text().split() if (n.dir / "stubs").exists() else []
    assert calls.count("inkscape") <= 1, calls


test_drawings.nest = dict(config=NEW, before=drawings)
for test in [test_grid, test_order, test_typing, test_power, test_power_in_letters, test_windows_as_pictures, test_window_list_without_alt, test_places_and_sizes, test_icons_come]:
    test.nest = dict(config=NEW, before=many)
