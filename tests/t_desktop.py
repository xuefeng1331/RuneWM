"""Bar, launcher, switcher, power menu, media keys: step 5 of the plan."""

import time

from nest import KEYS, LEFT, RIGHT


def by(wins):
    return {w.title: w for w in wins}


def bar(n, part):
    n.state()
    a, b = map(int, n.raw[f"bar-{part}"])
    return (a + b) * 5, 10


def rows(n):
    """the open menu's text, once it has been drawn"""
    def drawn():
        rows = [l.split(" ", 1)[1] for l in n.msg("state").splitlines() if l.startswith("menu-row")]
        return (rows,) if not rows or any(rows) else None
    time.sleep(.03)
    return n.until(drawn, "the menu to be drawn", 2)[0]


def entry(n, name, text):
    d = n.dir / "home/.local/share/applications"
    d.mkdir(parents=True, exist_ok=True)
    (d / f"{name}.desktop").write_text("[Desktop Entry]\nType=Application\n" + text)


def stubs(n):
    return (n.dir / "stubs").read_text() if (n.dir / "stubs").exists() else ""


def test_launcher(n):
    entry(n, "mine", f"Name=Zebra Painter\nKeywords=stripes;\nExec=sh -c \"echo ran it >> {n.dir}/ran\" %U\n")
    n.app("a")
    n.keys("super", "space")
    n.until(lambda: rows(n), "the menu")
    n.hears("a", "active 0")
    n.keys("s", "t", "r", "i", "p", "e", "s")
    assert any("Zebra Painter" in r for r in rows(n)), rows(n)
    n.keys("enter")
    n.until(lambda: (n.dir / "ran").exists(), "the app to run")
    assert not rows(n)
    n.keys("q")
    n.hears("a", "down q")
    assert not [l for l in n.heard("a") if l in ("down s", "up s", "down Return", "up Return", "up space")], n.heard("a")
    # shift, wrong words, erasing with a held key, Escape
    n.keys("super", "space")
    n.keys("shift", "z")
    for _ in range(20):
        n.keys("x")
    assert "Zxxx" in rows(n)[1]
    n.msg("key", KEYS["backspace"], 1)
    n.until(lambda: "> █" in rows(n)[1], "the held key to erase everything")
    n.msg("key", KEYS["backspace"], 0)
    n.keys("esc")
    assert not rows(n)
    n.hears("a", "active 1", 5)
    n.keys("super", "space")
    n.keys("super", "space")
    assert not rows(n)
    n.keys("super", "space")
    n.keys("super", "q")  # not while the menu is open
    n.keys("esc")
    n.settle()
    assert len(n.state()) == 1


def test_launcher_with_the_mouse(n):
    for i in range(30):
        entry(n, f"e{i}", f"Name=Entry {i:02}\nExec=sh -c \"echo {i} > {n.dir}/ran\"\n")
    n.app("a")
    n.click(*bar(n, "apps"))
    n.until(lambda: rows(n), "the menu")
    n.keys("e", "n", "t", "r", "y")
    x, y, w, h = map(int, n.raw["menu"][1:]) if n.state() and "menu" in n.raw else (0,) * 4
    for _ in range(16):
        n.msg("axis", 1)
    line = next(i for i, r in enumerate(rows(n)) if "Entry 12" in r)
    n.click((x + 5) * 10, (y + line) * 20 + 10)
    n.until(lambda: (n.dir / "ran").exists() and (n.dir / "ran").read_text() == "12\n", "Entry 12 to run")
    # a click outside only closes it
    n.click(*bar(n, "apps"))
    n.until(lambda: rows(n), "the menu")
    n.click(200, 800)
    assert not rows(n)
    n.click(210, 800)
    n.hears("a", "pressed 1 200 760")
    assert "pressed 1 190 760" not in n.heard("a")


def test_switcher(n):
    for t in "abc":
        n.app(t)
    w = by(n.settle())
    alt = lambda down: n.msg("key", KEYS["alt"], down)
    alt(1), n.keys("tab"), alt(0)
    n.settle()
    assert n.focus == w["b"].id
    alt(1), n.keys("tab"), alt(0)
    n.settle()
    assert n.focus == w["c"].id
    alt(1), n.keys("tab"), n.keys("tab")
    assert len(rows(n)) == 5
    alt(0)
    n.settle()
    assert n.focus == w["a"].id and not rows(n)
    # back with Shift, to another workspace, to a hidden window
    n.keys("super", "m")
    n.keys("super", "4")
    alt(1), n.keys("tab"), n.keys("shift", "tab"), n.keys("shift", "tab")
    assert any("hidden" in r for r in rows(n)), rows(n)
    alt(0)
    n.settle()
    assert n.ws == 1
    n.until(lambda: not any(l == "down Tab" for t in "abc" for l in n.heard(t)), "no Tab in the apps")
    # Escape keeps things as they are
    n.settle()
    before = n.focus
    alt(1), n.keys("tab"), n.keys("esc"), alt(0)
    n.settle()
    assert n.focus == before


def test_no_windows_to_switch(n):
    n.msg("key", KEYS["alt"], 1), n.keys("tab"), n.keys("tab"), n.msg("key", KEYS["alt"], 0)
    assert not rows(n)
    n.keys("super", "2")
    n.settle()
    assert n.ws == 2


def test_power_menu(n):
    n.app("a")
    n.keys("ctrl", "alt", "delete")
    assert "Lock" in rows(n)[1]
    n.keys("x")  # typing does not search here
    assert len(rows(n)) == 7
    n.keys("up"), n.keys("enter")
    n.until(lambda: "systemctl poweroff" in stubs(n), "power off")
    n.click(*bar(n, "power"))
    n.keys("down"), n.keys("enter")
    n.until(lambda: "systemctl suspend" in stubs(n), "suspend")
    n.click(*bar(n, "power"))
    n.keys("up"), n.keys("up"), n.keys("enter")
    n.until(lambda: "systemctl reboot" in stubs(n), "restart")
    n.kids.remove(n.wm)
    n.click(*bar(n, "power"))
    n.keys("down"), n.keys("down"), n.msg("key", KEYS["enter"], 1)
    assert n.wm.wait(5) == 0
    assert not list((n.dir / "run").glob("glyphwm-*.sock"))
    n.wm = n.kids[0]


def test_volume(n):
    (n.dir / "bin/wpctl").write_text(
        f'#!/bin/sh\necho "wpctl $*" >> {n.dir}/stubs\n[ "$1" = get-volume ] && echo "Volume: 0.42 [MUTED]"\nexit 0\n')
    n.until(lambda: n.state() or "bar-volume" in n.raw, "the volume", 5)
    n.click(*bar(n, "volume"))
    n.until(lambda: "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle" in stubs(n), "mute")
    n.msg("axis", -1)
    n.until(lambda: "wpctl set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+" in stubs(n), "louder")
    n.msg("key", 114, 1)  # held
    n.until(lambda: stubs(n).count("5%-") > 5, "quieter and quieter")
    n.msg("key", 114, 0)
    time.sleep(.2)
    count = stubs(n).count("5%-")
    time.sleep(.3)
    assert stubs(n).count("5%-") == count


def test_menu_over_fullscreen_and_drag(n):
    n.app("a", "--fullscreen")
    n.settle()
    n.keys("super", "space")
    assert rows(n)
    n.keys("esc")
    n.hears("a", "active 1", 3)
    n.keys("super", "f")
    n.app("b")
    b = by(n.settle())["b"]
    # opened in the middle of a drag
    n.go(b.x * 10 + 60, b.y * 20 + 10)
    n.msg("button", LEFT, 1)
    n.go(600, 600)
    n.keys("super", "space")
    n.go(700, 700)
    n.msg("button", LEFT, 0)
    n.keys("esc")
    n.settle()
    n.click(300, 300)
    n.settle()
    n.click(300, 500, RIGHT)
    n.until(lambda: any("pressed 3" in l for t in "ab" for l in n.heard(t)), "clicks to reach apps again")


def test_app_dies_under_the_menu(n):
    n.app("a")
    n.keys("alt", "tab")
    n.msg("key", KEYS["alt"], 1), n.keys("tab")
    n.apps["a"].kill()
    n.until(lambda: not n.state(), "a to go")
    n.msg("key", KEYS["alt"], 0)
    assert not rows(n)
    n.app("b")
    n.keys("q")
    n.hears("b", "down q")
