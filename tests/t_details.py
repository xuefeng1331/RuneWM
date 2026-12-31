"""The smaller things that can be set: each one has to be seen, and the biggest and the smallest value may not break anything."""
import subprocess, time

from t_notes import cards, comes, send

NEW = "start =\nwallpaper = stars\nsnow = off\nanimations = off\nicons = off\n"


def do(n, *what):
    for one in what:
        n.msg("do", "set " + one)
    n.still()


def part(n, name):
    n.state()
    return tuple(map(int, n.raw["module-" + name]))


def test_the_bar(n):
    clock, spaces = part(n, "clock")[2], part(n, "workspaces")[2]
    assert "part_text = clock << {} >>" not in n.msg("get", "part_text")
    config = next(n.dir.rglob("runewm/config"))
    before = config.read_text()
    config.write_text(before + "part_text = clock << {} >>\npart_text = cpu CPU {}\npart_text = volume " + "x" * 40 + "\n")
    n.until(lambda: part(n, "clock")[2] == clock + 60, "a longer clock"), n.still()
    config.write_text(before), n.until(lambda: part(n, "clock")[2] == clock, "the usual clock")
    # names need more room than letters, and those that aren't there are numbers
    do(n, "workspace_letters web chat music")
    assert part(n, "workspaces")[2] > spaces + 100, part(n, "workspaces")
    # all of them can be read, not only the current one: with a word the last one has more in it than a dot
    def last():
        x, y, w, h = part(n, "workspaces")
        there = n.pixels(x + w - 40, y + 6, 30, h - 12)
        return sum(p != there[0] for p in there)
    dot = last()
    do(n, "workspace_letters web chat code music games")
    assert dot < 40 < last(), (dot, last())
    do(n, "workspace_letters " + "w" * 13 + " b"), n.still()
    assert "chat" in n.msg("get", "workspace_letters")
    do(n, "bar left"), do(n, "bar bottom"), do(n, "bar top")
    seen = n.pixels(*part(n, "workspaces"))
    do(n, "workspace_colors #ff0000 #00ff00 #0000ff")
    now = n.pixels(*part(n, "workspaces"))
    assert now != seen and (255, 0, 0) in now and (0, 0, 255) in now
    do(n, "workspace_letters 1234567890", "bar_pad 40")
    assert part(n, "clock")[2] == clock + 58, part(n, "clock")
    for style in ("slim", "boxes", "island", "solid", "pills"):
        do(n, "bar_style " + style)


def test_a_bar_that_waits(n):
    # beside the parts, as one with the pointer on it looks different
    n.go(500, 0), n.until(lambda: n.raw_line("bar-clock"), "the bar")
    top = lambda: n.pixels(900, 14, 120, 12)
    n.still()
    there = top()
    n.go(500, 600), time.sleep(.25)
    assert top() == there, "it went at once"
    n.until(lambda: top() != there, "it to go", 3)
    # coming back in time counts
    n.go(500, 0), n.until(lambda: top() == there, "it to come back")
    n.go(500, 600), time.sleep(.2), n.go(500, 5), time.sleep(.8)
    assert top() == there, "it went with the pointer on it"


def test_windows_and_settings(n):
    n.app("one", "--color", "#804040"), n.still()
    x, y, w, h = n.window("one").area
    assert 900 <= w <= 980 and 460 <= h <= 540, (w, h)
    for size in ((800, 480), (3000, 2000), (1400, 700)):
        do(n, f"settings_width {size[0]}", f"settings_height {size[1]}")
        n.msg("do", "settings"), n.still(), n.state()
        x, y, w, h = map(int, n.raw["menu"][1:])
        assert x >= 0 and y >= 0 and x + w <= 1920 and y + h <= 1080 and (size[0] == 3000 or abs(w - size[0]) <= 20), (size, x, y, w, h)
        n.keys("esc"), n.still()
    # it lets through what is behind it, but only while it is carried
    x, y, w, h = n.window("one").area
    do(n, "drag_opacity 30")
    solid = n.pixel(x + w // 2, y + h // 2)
    n.go(x + w // 3, y + 12), n.msg("button", 272, 1), n.go(x + w // 3 + 60, y + 60), n.still()
    held = n.pixel(x + w // 2 + 60, y + h // 2 + 48)
    n.msg("button", 272, 0), n.still()
    after = n.pixel(x + w // 2 + 60, y + h // 2 + 48)
    assert held[0] < solid[0] - 30 and after[0] > solid[0] - 8, (solid, held, after)


def test_notes_and_sigil(n):
    do(n, "notes_newest_first on", "notes_colors #00ff00 #0000ff")
    send(n, "first"), comes(n, "first"), send(n, "second"), comes(n, "second"), n.still()
    place = lambda name: next(at for text, at in cards(n) if name in text)
    assert place("second")[1] < place("first")[1], cards(n)
    send(n, "-u", "critical", "third"), comes(n, "third"), n.still()
    assert (0, 0, 255) in n.pixels(*place("third")), "a warning in our own color"
    # the way it was
    do(n, "notes_newest_first off")
    assert place("second")[1] > place("first")[1], cards(n)
    # a sigil that isn't what it says
    look = lambda: n.pixels(20, 900, 700, 160)
    empty = look()
    do(n, "signature {user}", "signature_place bottomleft"), time.sleep(.2)
    named = look()
    assert named != empty
    do(n, "signature {user"), do(n, "signature %"), do(n, "signature %Q{host}%n%%"), do(n, "signature " + "{user}" * 200)
    assert n.state() is not None


def test_one_widget_in_other_colors(n):
    """only that one changes, and a mistake harms nothing"""
    config = next(n.dir.rglob("runewm/config"))
    def write(*lines):
        config.write_text(NEW + "widget_clock = topleft\nwidget_calendar = bottomleft\n" + "".join(l + "\n" for l in lines))
        n.until(lambda: all(l.split(" = ", 1)[1] in n.msg("get", l.split(" = ")[0]) for l in lines), lines), n.still()
    clock, calendar = (0, 40, 500, 300), (0, 700, 500, 380)
    n.still()
    write()
    before = n.pixels(*clock), n.pixels(*calendar)
    write("widget_color = clock #ff0000 #00ff00 #0000ff")
    after = n.pixels(*clock)
    assert (0, 0, 255) in after and (0, 255, 0) in after and (0, 0, 255) not in before[0]
    assert n.pixels(*calendar) == before[1], "the other one stays as it was"
    # a wrong name or color is said, and harms nothing
    n.expected += ["there is no widget called", "widget_color needs"]
    config.write_text(config.read_text() + "widget_color = clok #ff0000\nwidget_color = clock red\nwidget_color = clock\n")
    time.sleep(.5), n.still()
    assert (0, 0, 255) in n.pixels(*clock)


test_the_bar.nest = dict(config=NEW)
test_a_bar_that_waits.nest = dict(config=NEW + "bar_hide = on\nbar_hide_after = 600\nbar_tips = off\n")
test_windows_and_settings.nest = dict(config=NEW + "window_mode = free\nfloat_size = 50\n")
test_notes_and_sigil.nest = dict(config=NEW)
test_one_widget_in_other_colors.nest = dict(config=NEW + "widget_clock = topleft\nwidget_calendar = bottomleft\n")
