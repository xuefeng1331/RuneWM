"""The window that looks for a picture: one folder at a time, and the gallery only has what was added."""
import subprocess

from t_settings import choose, mark, press, rows, saved, spot, value, write

NEW = "start =\nanimations = off\nsnow = off\nicons = off\nwallpaper = plain\nrepeat_delay = 2000\n"


def before(n):
    for name in ("Pictures/one.png", "Pictures/two.jpg", "Pictures/Trip/three.png", "Downloads/four.webp"):
        file = n.dir / "home" / name
        file.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["magick", "-size", "64x36", "xc:#c81e1e", str(file)], check=True)
    (n.dir / "home/Pictures/notes.txt").write_text("no picture")


looks = lambda n: [l.split(" ", 4)[4] for l in n.msg("state").splitlines() if l.startswith("button") and " look " in l]
mine = lambda n: [l for l in looks(n) if "/" in l]
title = lambda n: n.menu()[0][2] if n.menu() else None


def test_add_pictures(n):
    n.msg("do", "settings wallpaper"), n.still()
    assert not mine(n) and "- No pictures yet" in rows(n), (looks(n), rows(n))
    choose(n, "Add picture")
    assert title(n) == "Add pictures" and set(looks(n)) == {"~/Pictures/Trip/", "~/Pictures/one.png", "~/Pictures/two.jpg"}, looks(n)
    # nothing is chosen, so the button does nothing
    press(n, "take")
    assert title(n) == "Add pictures"
    # two clicks take one back
    press(n, "look ~/Pictures/one.png"), press(n, "look ~/Pictures/two.jpg"), press(n, "look ~/Pictures/two.jpg")
    # into a folder and out again, what was chosen stays
    press(n, "look ~/Pictures/Trip/"), n.still()
    assert looks(n) == ["~/Pictures/Trip/three.png"]
    press(n, "look ~/Pictures/Trip/three.png")
    n.keys("backspace"), n.still()
    assert "~/Pictures/one.png" in looks(n)
    press(n, "take"), n.still()
    assert title(n) == "Settings" and [l for l in saved(n) if l.startswith("picture")] == ["picture = ~/Pictures/one.png", "picture = ~/Pictures/Trip/three.png"], saved(n)
    assert mine(n) == ["~/Pictures/Trip/three.png", "~/Pictures/one.png"], looks(n)
    # one of them on the screen, and out of the gallery
    press(n, "look ~/Pictures/one.png")
    n.until(lambda: "wallpaper = ~/Pictures/one.png" in saved(n), "the wallpaper")
    press(n, "away ~/Pictures/Trip/three.png")
    n.until(lambda: mine(n) == ["~/Pictures/one.png"], "it to be gone")
    assert (n.dir / "home/Pictures/Trip/three.png").exists(), "only out of the gallery"


def test_keys_and_names(n):
    n.msg("do", "settings wallpaper"), n.still()
    choose(n, "Add picture")
    write(n, "tw"), n.still()
    assert looks(n) == ["~/Pictures/two.jpg"]
    write(n, "q")
    assert "- Nothing here has a name like that" in rows(n), rows(n)
    n.keys("ctrl", "backspace")
    # a path goes there
    write(n, "~/"), n.keys("enter"), n.still()
    assert set(looks(n)) >= {"~/Downloads/", "~/Pictures/"}, looks(n)
    n.keys("tab"), n.still()
    assert looks(n) and looks(n) != [], looks(n)
    press(n, "place Downloads"), n.still()
    assert looks(n) == ["~/Downloads/four.webp"]
    n.keys("enter"), n.still()
    assert "picture = ~/Downloads/four.webp" in saved(n) and title(n) == "Settings"
    # Esc leaves everything as it is, and the settings are back
    choose(n, "Add picture_folder")
    assert title(n) == "Add a folder"
    n.keys("esc"), n.still()
    assert title(n) == "Settings" and not any(l.startswith("picture_folder") for l in saved(n))
    choose(n, "Add picture_folder")
    press(n, "place Pictures"), press(n, "take"), n.still()
    assert "picture_folder = ~/Pictures" in saved(n), saved(n)


def test_from_a_list(n):
    n.msg("do", "settings lock screen"), n.still()
    mark(n, "Wallpaper"), press(n, "field")
    press(n, "pick + Choose a picture"), n.still()
    assert title(n) == "Choose a picture" and not any("button" in l and l.endswith(" take") for l in n.msg("state").splitlines())
    x, y, w, h = [int(v) for v in n.raw_line("menu")[2:]]
    # held at its frame
    n.drag((x + 300, y + 5), (x + 340, y + 65))
    assert [int(v) for v in n.raw_line("menu")[2:4]] == [x + 40, y + 60]
    press(n, "look ~/Pictures/one.png"), n.still()
    assert "lock_wallpaper = ~/Pictures/one.png" in saved(n) and value(n, "Wallpaper") == "~/Pictures/one.png", rows(n)
    assert spot(n, "field")


for test in test_add_pictures, test_keys_and_names, test_from_a_list:
    test.nest = dict(config=NEW, before=before)
