"""Whole looks: put on, taken off, saved, and nothing else in the file touched."""
import subprocess
import time

from t_overview import NEW, do


def file(n):
    return (n.dir / "home/.config/runewm/config").read_text()


def buttons(n):
    return [(int(x), int(y), name) for _, x, y, name in (l.split(" ", 3) for l in n.msg("state").splitlines() if l.startswith("button"))]


def cards(n):
    """the looks that can be seen, the marked one, and the one that is on"""
    strip = lambda c: c.strip(">!")
    there = {b.split("look ", 1)[1] for _, _, b in buttons(n) if b.startswith("look ")}
    all = [c for _, _, t in n.menu() for c in t[2:].split(", ") if strip(c) in there]
    return [strip(c) for c in all], next((strip(c) for c in all if c.startswith(">")), None), next((strip(c) for c in all if c.endswith("!")), None)


def test_on_and_off(n):
    before = file(n)
    n.kitty("one"), n.still()
    do(n, "look sakura"), n.still()
    assert n.msg("get", "theme").strip().endswith("sakura") and "terminal = foot" in file(n) and "# my file" in file(n)
    # what only the look before had goes with it, so two looks never mix
    do(n, "look winter"), n.still()
    assert "letters = 花" not in file(n) and n.msg("get", "bar_margin").strip().endswith("10")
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


def test_changed_meanwhile(n):
    """a look goes again as a whole, also when the theme isn't its own, and a saved one brings all of itself back"""
    get = lambda key: n.msg("get", key).strip().split(" = ")[-1]
    do(n, "set look_colors off"), do(n, "set theme nord"), do(n, "set gaps 3"), n.still()
    usual = get("radius"), get("shadow"), get("bar_margin")
    do(n, "look sakura"), n.still()
    assert (get("theme"), get("gaps")) == ("nord", "12") and (get("radius"), get("shadow"), get("bar_margin")) != usual
    n.msg("do", "settings looks"), n.still()
    assert cards(n)[2] == "sakura", cards(n)
    n.keys("esc"), do(n, "look yuki"), n.still()
    assert get("gaps") == "3" and get("shadow") == usual[1], file(n)
    # all of it is as it was when it was saved, and the next one starts from there
    do(n, "set look_colors on"), do(n, "set theme yuki"), do(n, "set gaps 20"), n.still()
    do(n, "look save mine"), n.still()
    said = (n.dir / "home/.config/runewm/looks/mine").read_text()
    assert "rest = usual" in said and "gaps = 20" in said, said
    was = {key: get(key) for key in ("theme", "accent", "snow", "frame", "gaps", "radius")}
    for change in ("theme nord", "accent #123456", "snow off", "frame square", "gaps 5", "radius 2", "icons_size 96"):
        do(n, "set " + change)
    n.still(), do(n, "look mine"), n.still()
    assert {key: get(key) for key in was} == was and get("icons_size") == "96", file(n)
    n.msg("do", "settings looks"), n.still(), [n.keys("down") for _ in range(3)], n.still()
    assert any(t.endswith("mine!") for _, _, t in n.menu()), n.menu()
    n.keys("esc"), do(n, "look winter"), n.still()
    # what was set by hand before it is there again
    do(n, "look back"), do(n, "look yuki"), n.still()
    assert get("theme") == "yuki" and get("radius") == "2" and get("gaps") == "5", file(n)


def test_mine_stays(n):
    """what was set by hand is still there after any number of looks: sizes, the sigil, and everything a look doesn't speak of"""
    get = lambda key: n.msg("get", key).strip().split(" = ")[-1]
    mine = dict(icons_size="96", signature="me", widget_size="1.5", opacity="90", notes_time="9", main_size="70")
    for key, value in mine.items():
        do(n, f"set {key} {value}")
    do(n, "set gaps 26")
    for look in "sakura", "phosphor", "nothing", "winter", "yuki":
        do(n, f"look {look}"), n.still()
        assert {key: get(key) for key in mine} == mine, look
    # yuki says nothing about gaps, so mine are back
    assert get("gaps") == "26" and "gaps = 26" in file(n)
    # changed on top of a look, it is mine too
    do(n, "look sakura"), do(n, "set radius 33"), do(n, "look yuki"), n.still()
    assert get("radius") == "33", file(n)
    # the switches: nothing that is off is touched
    do(n, "set look_wallpaper off"), do(n, "set look_bar off"), do(n, "set look_sigil on"), do(n, "look deep sea"), n.still()
    assert get("wallpaper") == "mountains" and get("bar_style") == "pills" and get("theme") != "yuki", file(n)
    do(n, "look sakura"), n.still()
    assert get("signature") == "花見"
    # a desktop from before RuneWM took notes: what fits to a look counts as the look's
    (n.dir / "home/.local/state/runewm/look-on").unlink()
    do(n, "settings"), n.still()
    assert cards(n)[2] == "sakura", cards(n)
    do(n, "settings"), do(n, "look winter"), n.still()
    assert get("shadow_color") == "#000000" and get("icons_size") == "96" and get("radius") == "14", file(n)


def test_gallery(n):
    do(n, "settings"), n.still()
    all, marked, on = cards(n)
    assert all[:4] == ["yuki", "winter", "sakura", "futhark"] and len(all) == 11 and marked == on == "yuki", (all, marked, on)
    for key, there in ("right", "winter"), ("down", "deep sea"), ("down", "control room"), ("left", "paper"), ("left", "amber"), ("right", "paper"), ("up", "northern lights"), ("up", "yuki"), ("left", "nothing"):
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


def pictures(n):
    """fourteen pictures of the user: two that are fine, art in letters, a huge one, a broken one and some more"""
    folder = n.dir / "home/Pictures/deep"
    folder.mkdir(parents=True)
    make = lambda name, *how: subprocess.run(["magick", *how, str(folder / name)], check=True)
    make("a red one.png", "-size", "400x900", "xc:#c03030"), make("b green.jpg", "-size", "1600x900", "xc:#30a030")
    (folder / "c broken.png").write_text("not a picture"), (folder / "d art.txt").write_text("hello\n wide\n  world")
    make("e big.jpg", "-size", "9000x6000", "xc:#3030c0")
    for c in "fghijklmn":
        make(f"{c}.png", "-size", "64x64", "xc:#808080")


def test_paper_cards(n):
    do(n, "settings wallpaper"), n.still()
    all, marked, on = cards(n)
    home = "~/Pictures/deep/"
    assert all == ["mountains", "aurora", "ocean", "yggdrasil", "stars", "runes", "plain"] + [home + f for f in ("a red one.png", "b green.jpg", "c broken.png", "d art.txt")], all
    assert marked == on == n.msg("get", "wallpaper").strip(), (marked, on)
    do(n, "settings"), do(n, "settings wallpaper"), n.still()
    place = lambda name: next((x, y) for x, y, b in buttons(n) if b.endswith("look " + home + name))
    # they come one by one, and nobody has to wait for them
    x, y = place("a red one.png")
    n.until(lambda: n.pixel(x, y - 20)[0] > 150, "the red one", 15)
    x, y = place("b green.jpg")
    n.until(lambda: n.pixel(x, y - 20)[1] > 120, "the green one", 15)
    # to the end of what is seen and around, never to a picture that is not
    n.keys("home"), n.still()
    at = cards(n)[0].index(cards(n)[1])
    for _ in range(19 - at):
        n.keys("right")
    assert cards(n)[1] == "mountains", cards(n)
    n.keys("left")
    assert cards(n)[1] == home + "l.png", cards(n)
    n.keys("right")
    # one press puts it on, and the mark says so
    n.click(*place("b green.jpg")), n.still()
    assert n.msg("get", "wallpaper").strip() == home + "b green.jpg" and cards(n)[2] == home + "b green.jpg", cards(n)
    n.keys("esc"), n.keys("esc"), n.still()
    assert n.pixel(3, 500)[1] > n.pixel(3, 500)[0], n.pixel(3, 500)
    # all of them; the one that is on is the first now
    do(n, "settings wallpaper"), n.still()
    assert cards(n)[0][7] == home + "b green.jpg", cards(n)
    more = lambda: next(((x, y) for x, y, t in n.menu() if " pictures" in t and "- All" in t), None)
    n.go(*n.menu()[1][:2])
    while not more():
        n.msg("axis", 1), n.still()
    n.click(*more()), n.still()
    # the mark is on the first new line, and the arrows go through all of them
    assert cards(n)[1] == home + "m.png", cards(n)
    n.keys("right")
    assert cards(n)[1] == home + "n.png", cards(n)
    n.keys("up"), n.keys("up"), n.still()
    x, y = place("e big.jpg")
    n.until(lambda: n.pixel(x, y - 20)[2] > 150, "the big one", 20)
    # a page further and back again starts from the beginning
    do(n, "settings theme"), do(n, "settings wallpaper")
    assert cards(n)[0][0] == "mountains" and home + "m.png" not in cards(n)[0], cards(n)
    # the same shortcut again closes it
    do(n, "settings wallpaper"), n.still()
    assert not n.menu(), n.menu()


def test_paper_from_afar(n):
    do(n, "settings wallpaper"), n.still()
    # one that nobody added is there as long as it is on
    (n.dir / "far").mkdir(), subprocess.run(["magick", "-size", "64x64", "xc:#30a030", str(n.dir / "far/away.png")], check=True)
    do(n, f"set wallpaper {n.dir}/far/away.png"), n.still()
    assert cards(n)[2] == f"{n.dir}/far/away.png", cards(n)


for test in [test_at_night, test_on_and_off, test_mine_stays, test_gallery, test_the_change, test_with_included_files, test_paper_cards, test_paper_from_afar]:
    test.nest = dict(config="# my file\nterminal = foot\nrepeat_delay = 1000\n" + NEW)
test_paper_cards.nest = dict(test_paper_cards.nest, before=pictures)
test_paper_cards.nest["config"] += "picture_folder = ~/Pictures\n"
