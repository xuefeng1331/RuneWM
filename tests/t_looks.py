"""Whole looks: put on, taken off, saved, and nothing else in the file touched."""
import time

from t_overview import NEW, do


def file(n):
    return (n.dir / "home/.config/runewm/config").read_text()


def buttons(n):
    return [(int(x), int(y), name) for _, x, y, name in (l.split(" ", 3) for l in n.msg("state").splitlines() if l.startswith("button"))]


def cards(n):
    """the looks that can be seen, the marked one, and the one that is on"""
    all = [c for _, _, t in n.menu() if t[:2] in ("- ", "* ") and ", " in t for c in t[2:].split(", ")]
    strip = lambda c: c.strip(">!")
    return [strip(c) for c in all], next((strip(c) for c in all if c.startswith(">")), None), next((strip(c) for c in all if c.endswith("!")), None)


def test_on_and_off(n):
    before = file(n)
    n.kitty("one"), n.still()
    do(n, "look sakura"), n.still()
    assert n.msg("get", "theme").strip().endswith("sakura") and "terminal = foot" in file(n) and "# my file" in file(n)
    # what a look doesn't say is as it was at first, so two looks never mix
    do(n, "look winter"), n.still()
    assert "signature = 花見" not in file(n) and n.msg("get", "bar_margin").strip().endswith("10")
    do(n, "look back"), n.still()
    assert n.msg("get", "theme").strip().endswith("sakura")
    do(n, "look back"), n.still()
    assert n.msg("get", "theme").strip().endswith("yuki") and n.msg("get", "radius").strip().endswith("14")
    # back to the settings from before both of them
    do(n, "look save mine"), do(n, "look amber"), do(n, "look mine"), n.still()
    assert n.msg("get", "bar_margin").strip().endswith("10")
    # nothing wrong gets in
    now = file(n)
    (n.dir / "home/.config/runewm/looks/bad").write_text("gaps = 4\nstart = touch " + str(n.dir / "ran") + "\n")
    for bad in "bad", "../config", ".x", "no such", "save winter", "save a/b", "save back":
        n.msg("do", "look " + bad, check=False)
    n.still()
    assert file(n) == now and not (n.dir / "ran").exists()
    assert before.splitlines()[0] in now


def test_gallery(n):
    do(n, "settings"), n.still()
    all, marked, on = cards(n)
    assert all[:4] == ["yuki", "winter", "sakura", "futhark"] and len(all) == 12 and marked == "yuki" and on is None, (all, marked, on)
    for key, there in ("right", "winter"), ("down", "deep sea"), ("down", "paper"), ("left", "amber"), ("left", "phosphor"), ("right", "amber"), ("up", "northern lights"), ("up", "yuki"), ("left", "nothing"):
        n.keys(key)
        assert cards(n)[1] == there, (key, cards(n), there)
    n.keys("enter"), n.still()
    assert cards(n)[2] == "nothing" and n.msg("get", "theme").strip().endswith("nord")
    # with the mouse: one press
    x, y = next((x, y) for x, y, name in buttons(n) if name.endswith("look paper"))
    n.click(x, y), n.still()
    assert cards(n)[2] == "paper" and n.msg("get", "theme").strip().endswith("paper")
    # save one, by its name
    x, y = next((x, y) for x, y, t in n.menu() if t.endswith("Save the look"))
    n.click(x, y)
    for c in "mine":
        n.keys(c)
    n.keys("enter"), n.still()
    assert (n.dir / "home/.config/runewm/looks/mine").exists()
    n.keys("end")
    x, y = next((x, y) for x, y, t in n.menu() if t.endswith("Look before"))
    n.click(x, y), n.keys("home"), n.still()
    assert cards(n)[2] == "nothing", n.menu()


def test_the_change(n):
    """the old desktop turns into the new one, under the settings; and the settings can be used meanwhile"""
    n.app("red", "--color", "#c04040"), do(n, "set wallpaper_time 2000"), do(n, "set wallpaper_change fade"), n.still()
    before = n.pixel(3, 500)
    n.msg("do", "look paper"), time.sleep(.3)
    half = n.pixel(3, 500)
    n.still()
    after = n.pixel(3, 500)
    assert after[0] > 200 and before[0] < 60 and before[0] + 15 < half[0] < after[0] - 15, (before, half, after)
    # another one while the first is still on its way, and a window that goes at that moment
    n.msg("do", "look sakura"), time.sleep(.2), n.msg("do", "look winter"), n.msg("do", "close"), n.msg("do", "look back"), n.still()
    # without animations there is no way in between
    do(n, "set animations off"), n.msg("do", "look paper"), time.sleep(.3)
    assert n.pixel(3, 500)[0] > 200


def test_with_included_files(n):
    """a file that is included has no say over a look, and stays as it is"""
    rice = n.dir / "home/.config/runewm/rice.conf"
    rice.write_text("gaps = 22\ntheme = rose\n")
    with open(n.dir / "home/.config/runewm/config", "a") as f:
        f.write("include = rice.conf\n")
    n.until(lambda: n.msg("get", "gaps").strip().endswith("22"), "the included file")
    do(n, "look amber"), n.still()
    assert n.msg("get", "theme").strip().endswith("amber") and n.msg("get", "gaps").strip().endswith("0")
    do(n, "look back"), n.still()
    assert n.msg("get", "theme").strip().endswith("rose") and n.msg("get", "gaps").strip().endswith("22")
    assert rice.read_text() == "gaps = 22\ntheme = rose\n"


def test_at_night(n):
    clock = lambda minutes: "%02d:%02d" % divmod((time.localtime().tm_hour * 60 + time.localtime().tm_min + minutes) % 1440, 60)
    n.still()
    dark = n.pixel(3, 500)
    do(n, "set theme paper"), n.still()
    assert n.pixel(3, 500)[0] > 200
    do(n, "set night_theme yuki"), do(n, f"set night_hours {clock(-60)}-{clock(60)}"), n.still()
    assert n.pixel(3, 500) == dark and n.msg("get", "theme").strip().endswith("paper"), (n.pixel(3, 500), dark, n.msg("get", "theme"), n.msg("get", "night_hours"))
    # the day can be changed at night, and it is said that nothing is to be seen of it
    do(n, "settings"), n.keys("tab"), n.keys("right"), n.still()
    assert "theme = yuki" in file(n) and any("It is night now" in t for _, _, t in n.menu()), n.menu()
    n.keys("left"), n.keys("esc"), n.still()
    assert "theme = paper" in file(n).splitlines(), (n.menu(), file(n))
    # it ends by itself
    do(n, f"set night_hours {clock(-60)}-{clock(1)}"), n.still()
    assert n.pixel(3, 500) == dark
    n.until(lambda: n.pixel(3, 500)[0] > 200, "the morning", 65)


for test in [test_at_night, test_on_and_off, test_gallery, test_the_change, test_with_included_files]:
    test.nest = dict(config="# my file\nterminal = foot\nrepeat_delay = 1000\n" + NEW)
