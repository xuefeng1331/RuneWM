"""All workspaces at once: with the mouse, with keys, and what else may happen meanwhile."""
import time

LEFT, RIGHT, MIDDLE = 0x110, 0x111, 0x112
NEW = "start =\nwallpaper = plain\nsnow = off\nicons = off\nspeed = 3\n"


def do(n, *what):
    n.msg("do", *what)


def lines(n, start):
    return {l.split()[0]: tuple(map(int, l.split()[1:])) for l in n.msg("state").splitlines() if l.startswith(start)}


def there(n):
    """open, the workspace that is picked, its window; or nothing"""
    line = next((l.split() for l in n.msg("state").splitlines() if l.startswith("map ")), None)
    return line and (line[1] == "true", int(line[2]), int(line[3]))


def middle(box):
    x, y, w, h = box
    return x + w // 2, y + h // 2


def some(n):
    n.app("one", "--color", "#c04040"), n.app("two", "--color", "#40c040")
    do(n, "workspace 3"), n.app("three", "--color", "#4060c0"), do(n, "workspace 1"), n.still()
    n.until(lambda: n.ws == 1 or n.state() and n.ws == 1, "the first workspace")
    return {w.title: w.id for w in n.state()}


def opened(n):
    do(n, "overview"), n.still()
    assert there(n)[0], there(n)


def closed(n):
    n.until(lambda: there(n) is None, "it to close"), n.still()


def test_pictures_and_clicks(n):
    ids = some(n)
    opened(n)
    wins, spaces = lines(n, "map-win"), lines(n, "map-ws")
    assert sorted(spaces) == [f"map-ws{i}" for i in range(1, 6)], spaces
    # each window is there in its colour
    for title, colour in ("one", (0xc0, 0x40, 0x40)), ("two", (0x40, 0xc0, 0x40)), ("three", (0x40, 0x60, 0xc0)):
        x, y = middle(wins[f"map-win{ids[title]}"])
        n.until(lambda: n.pixel(x, y) == colour, f"{title} at {x},{y}: {n.pixel(x, y)}")
    # what an app draws now can be seen there
    n.go(*middle(wins[f"map-win{ids['two']}"]))
    assert there(n) == (True, 1, ids["two"])
    # apps hear nothing of all this
    heard = len(n.heard("two"))
    n.keys("a"), n.go(*middle(wins[f"map-win{ids['three']}"]))
    assert not any(l.startswith(("down", "pressed", "motion", "enter")) for l in n.heard("two")[heard:]), n.heard("two")[heard:]
    n.click(*middle(wins[f"map-win{ids['three']}"])), closed(n)
    n.state()
    assert n.ws == 3 and n.focus == ids["three"]
    x, y, w, h = n.window("three").content
    assert n.pixel(x + 50, y + 50) == (0x40, 0x60, 0xc0)
    # an empty one, and nothing at all
    opened(n), n.click(*middle(lines(n, "map-ws")["map-ws2"])), closed(n)
    assert n.state() is not None and n.ws == 2
    opened(n), n.click(5, 1070), closed(n)
    assert n.state() is not None and n.ws == 2


def test_dragging(n):
    ids = some(n)
    opened(n)
    wins, spaces = lines(n, "map-win"), lines(n, "map-ws")
    n.drag(middle(wins[f"map-win{ids['one']}"]), middle(spaces["map-ws2"])), n.still()
    assert n.window("one").ws == 2 and there(n)[0], n.state()
    x, y = middle(lines(n, "map-win")[f"map-win{ids['one']}"])
    n.go(5, 1070)
    assert spaces["map-ws2"][0] < x < spaces["map-ws2"][0] + spaces["map-ws2"][2]
    n.until(lambda: n.pixel(x, y) == (0xc0, 0x40, 0x40), "it on its new workspace")
    # to nowhere, and back to where it was: nothing happens
    for end in (5, 1070), (x + 60, y + 40):
        n.drag((x, y), end), n.still()
        assert n.window("one").ws == 2 and there(n)[0]
    # the middle button closes a window
    n.click(*middle(lines(n, "map-win")[f"map-win{ids['two']}"]), MIDDLE)
    n.until(lambda: n.win("^two$") is None, "it to go")
    assert there(n)[0]
    do(n, "overview"), closed(n)
    assert n.ws == 1 and not [w for w in n.state() if w.ws == 1]
    # the one that was moved is as big as its workspace
    do(n, "workspace 2"), n.still()
    n.until(lambda: n.window("one").drawn[0] > 1800, "a tile alone")


def test_keys(n):
    ids = some(n)
    n.keys("super", "o"), n.still()
    assert there(n) == (True, 1, ids["two"]), there(n)
    n.keys("right"), n.keys("right")
    assert there(n) == (True, 3, 0)
    n.keys("down")
    assert there(n)[1] in (4, 5)
    n.keys("up"), n.keys("left"), n.keys("left"), n.keys("left")
    assert there(n)[1] == 1
    n.keys("tab"), n.keys("tab")
    picked = there(n)
    n.keys("enter"), closed(n)
    assert n.state() and n.ws == picked[1] and n.focus == picked[2]
    # a number goes there at once, escape stays
    n.keys("super", "o"), n.still(), n.keys("4"), closed(n)
    assert n.state() is not None and n.ws == 4
    n.keys("super", "o"), n.still(), n.keys("right"), n.keys("esc"), closed(n)
    assert n.state() is not None and n.ws == 4
    n.keys("super", "o"), n.still(), n.keys("super", "1"), closed(n)
    assert n.state() is not None and n.ws == 1
    # and the app has the keyboard again
    front = next(w.title for w in n.state() if w.id == n.focus)
    n.keys("a"), n.hears(front, "down a")
    typed = [(title, l) for title in ids for l in n.heard(title) if l.startswith(("down", "up")) and l[-2:] != " a" and "Super" not in l]
    assert not typed, typed


def test_meanwhile(n):
    ids = some(n)
    # wildly
    for i in range(9):
        do(n, "overview"), time.sleep(.03 * (i % 4))
    n.until(lambda: there(n) and there(n)[0], "open in the end"), n.still()
    # windows come and go
    n.app("four", "--color", "#c0c040"), n.still()
    assert there(n)[0]
    n.until(lambda: len(lines(n, "map-win")) == 4, "the new one")
    do(n, f"show {ids['three']}"), closed(n)
    assert n.state() and n.ws == 3
    # a menu takes its place, and the bar goes on working
    opened(n), do(n, "apps"), n.still()
    assert there(n) is None and n.menu()
    n.keys("esc"), n.still()
    opened(n), n.click(*n.bar("workspace0")), closed(n)
    assert n.state() and n.ws == 1
    # a new look, in the middle of it
    opened(n), do(n, "set theme paper"), n.still()
    assert there(n) is None
    # and the window in front has the keyboard again
    n.state(), n.keys("q")
    front = next(w.title for w in n.state() if w.id == n.focus)
    n.until(lambda: "down q" in n.heard(front), "the keyboard to be back")
    for style in "names", "windows":
        do(n, "set overview_shows", style), do(n, "set overview_empty", "off" if style == "names" else "on"), opened(n)
        assert len(lines(n, "map-ws")) == (2 if style == "names" else 5), lines(n, "map-ws")
        do(n, "overview"), closed(n)
    # it is gone when the screen changes its size, and when nothing moves
    opened(n), do(n, "set resolution 1280x720"), n.still()
    assert there(n) is None
    do(n, "set animations off"), opened(n), do(n, "overview"), closed(n)


def test_locking_ends_it(n):
    conf = n.dir / "home/.config/hypr"
    conf.mkdir(parents=True)
    (conf / "hyprlock.conf").write_text("general {\n immediate_render = true\n}\nbackground {\n monitor =\n color = rgb(00ff00)\n}\nanimations {\n enabled = false\n}\n")
    some(n), opened(n)
    lock = n.spawn(["/usr/bin/hyprlock"])
    n.until(lambda: n.state() and "locked" in n.raw and n.pixel(300, 300) == (0, 255, 0), "the lock screen", 15)
    # nothing of it is left, and it can't be opened from here. Never Enter in here: a wrong password counts.
    n.keys("super", "o"), do(n, "overview"), n.click(960, 540), n.keys("tab"), time.sleep(.3)
    assert there(n) is None and n.pixel(960, 700) == (0, 255, 0) and n.state() is not None and n.ws == 1
    lock.kill(), lock.wait()


test_locking_ends_it.needs = ["hyprlock"]


for test in [test_pictures_and_clicks, test_dragging, test_keys, test_meanwhile, test_locking_ends_it]:
    test.nest = dict(config=NEW)
