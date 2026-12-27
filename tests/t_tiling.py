"""How tiles share the screen: every layout, tabs, windows on their own, and going from one to the next."""
LEFT, RIGHT, MIDDLE = 0x110, 0x111, 0x112
NEW = "start =\nwallpaper = plain\nsnow = off\nanimations = off\nicons = off\n"
KINDS = ["halves", "main", "columns", "rows", "grid", "tabs"]
COLOURS = ["#c04040", "#40c040", "#4060c0", "#c0c040", "#c040c0"]


def do(n, *what):
    n.msg("do", *what)


def open_some(n, count, first=0):
    for i in range(first, first + count):
        n.app(f"w{i}", "--color", COLOURS[i % 5])


def at(n, i):
    return n.window(f"w{i}")


def front(n):
    wins = n.state()
    return next((w.title for w in wins if w.id == n.focus), None)


def covers(n, windows, gaps=40):
    """the tiles fill the room and none is on another"""
    boxes = [(w.x, w.y, w.w, w.h) for w in windows]
    for i, a in enumerate(boxes):
        for b in boxes[i + 1:]:
            assert a[0] + a[2] <= b[0] or b[0] + b[2] <= a[0] or a[1] + a[3] <= b[1] or b[1] + b[3] <= a[1], (a, b)
    room = sum(w * h for _, _, w, h in boxes)
    left, top = min(b[0] for b in boxes), min(b[1] for b in boxes)
    right, bottom = max(b[0] + b[2] for b in boxes), max(b[1] + b[3] for b in boxes)
    assert room == (right - left) * (bottom - top), boxes
    return right - left, bottom - top


def test_every_layout(n):
    open_some(n, 5)
    n.still()
    whole = covers(n, n.state())
    for kind in KINDS:
        do(n, "tiling", kind), n.still()
        wins = [at(n, i) for i in range(5)]
        if kind == "tabs":
            assert len({(w.x, w.y, w.w, w.h) for w in wins}) == 1 and sum("visible" in w.flags for w in wins) == 1, wins
        else:
            assert covers(n, wins) == whole, (kind, wins)
        if kind == "columns":
            assert len({w.y for w in wins}) == 1 and max(w.w for w in wins) - min(w.w for w in wins) <= 1, wins
            assert [w.title for w in sorted(wins, key=lambda w: w.x)] == ["w0", "w1", "w2", "w3", "w4"]
        if kind == "main":
            assert wins[0].w > wins[1].w and wins[0].h > wins[1].h and len({w.x for w in wins[1:]}) == 1, wins
        # what an app draws is as big as it was told
        n.until(lambda: all(w.drawn == w.content[2:] for w in n.state() if "visible" in w.flags), f"apps to fit into {kind}")
    # it can come back, and other workspaces have their own
    do(n, "tiling next"), n.still()
    assert covers(n, [at(n, i) for i in range(5)]) == whole
    do(n, "tiling columns"), do(n, "workspace 2")
    open_some(n, 2, 5), n.still()
    do(n, "tiling rows"), n.still()
    assert at(n, 5).x == at(n, 6).x
    do(n, "workspace 1"), n.still()
    assert len({at(n, i).y for i in range(5)}) == 1
    # the settings count for all of them again
    do(n, "set tiling grid"), n.still()
    assert len({at(n, i).y for i in range(5)}) == 2
    do(n, "workspace 2"), n.still()
    assert at(n, 5).y == at(n, 6).y


def test_the_big_window(n):
    do(n, "set tiling main"), do(n, "set main_size 60")
    open_some(n, 4), n.still()
    big = at(n, 0)
    assert abs(big.w / 192 - .6) < .02 and at(n, 1).x == big.x + big.w, n.state()
    for side, there in ("right", lambda b, o: b.x == o.x + o.w), ("top", lambda b, o: o.y == b.y + b.h), ("bottom", lambda b, o: b.y == o.y + o.h), ("middle", lambda b, o: b.x + b.w == o.x):
        do(n, "set main_side", side), n.still()
        assert there(at(n, 0), at(n, 1)), (side, n.state())
    do(n, "set main_side left"), n.still()
    # dragged, it keeps its size when windows come and go
    x, y, w, h = at(n, 0).content
    n.drag((x + w + 3, y + h // 2), (700, y + h // 2)), n.still()
    big = at(n, 0)
    assert abs(big.w - 70) <= 1, big
    open_some(n, 1, 4), n.still()
    assert at(n, 0).w == big.w, (at(n, 0), big)
    # another one gets its place, and back
    do(n, "promote"), n.still()
    assert at(n, 4).x == big.x and at(n, 4).w == big.w and front(n) == "w4", n.state()
    do(n, "promote"), n.still()
    assert at(n, 4).x != big.x
    # new ones may take it at once
    do(n, "set new_place first"), n.app("newest"), n.still()
    assert n.window("newest").w == big.w
    do(n, "set main_count 2"), n.still()
    assert len([w for w in n.state() if w.x == 0]) == 2, n.state()


def test_tabs(n):
    do(n, "set tiling tabs")
    open_some(n, 3), n.still()
    x, y, w, h = at(n, 2).content
    n.until(lambda: n.pixel(x + 100, y + 100) == (0x40, 0x60, 0xc0), "the newest in front")
    # they are on the frame, side by side, and a click picks one
    n.click(x + 60, y - 10), n.still()
    n.until(lambda: front(n) == "w0" and n.pixel(x + 100, y + 100) == (0xc0, 0x40, 0x40), "the first in front")
    n.click(x + 260 + 60, y - 10)
    n.until(lambda: front(n) == "w1", "the second")
    # keys go along them, and stop at the end
    do(n, "focus right")
    assert front(n) == "w2"
    do(n, "focus right")
    assert front(n) == "w2"
    do(n, "focus next")
    assert front(n) == "w0"
    do(n, "focus previous")
    assert front(n) == "w2"
    # their order can be changed
    do(n, "push left"), do(n, "focus right")
    assert front(n) == "w1"
    # the middle button closes one that is not in front
    n.click(x + 60, y - 10, MIDDLE)
    n.until(lambda: n.win("^w0$") is None, "it to go")
    assert front(n) == "w1"
    # the wheel goes along them
    n.go(x + 60, y - 10), n.msg("axis", "1"), n.still()
    assert front(n) == "w2"
    # what is behind gets no clicks and nothing shines through
    do(n, "set opacity 50"), n.still()
    n.until(lambda: "visible" not in at(n, 1).flags, "one of them only")
    # they may take all the room
    do(n, "set tab_width 0"), n.still()
    n.click(x + 700, y - 10)
    n.until(lambda: front(n) == "w2", "the first of two wide ones")
    do(n, "set tab_width 26"), n.still()
    # one dragged out by its tab floats, and comes back as a tile when it is let go
    do(n, "set opacity 100"), n.still()
    n.drag((x + 60, y - 10), (900, 600)), n.still()
    assert len([w for w in n.state() if "visible" in w.flags]) == 1, n.state()
    # closing the last ones leaves nothing strange
    do(n, "close"), n.until(lambda: len(n.state()) == 1, "one left"), do(n, "close")
    n.until(lambda: not n.state(), "none left")


def test_alone(n):
    open_some(n, 1), n.still()
    x, y, w, h = at(n, 0).content
    do(n, "set gaps_out 20"), do(n, "set alone close"), n.still()
    c = at(n, 0).content
    assert c[0] <= 2 and c[2] >= 1916, c
    do(n, "set alone bare"), n.still()
    c = at(n, 0).content
    assert c[0] == 0 and c[2] == 1920 and c[1] + c[3] == 1080, c
    n.until(lambda: n.pixel(0, 600) == (0xc0, 0x40, 0x40) == n.pixel(1919, 1079) == n.pixel(5, c[1]), "the app from edge to edge")
    # a second one, and all is as usual
    open_some(n, 1, 1), n.still()
    assert at(n, 0).content[0] > 20 and at(n, 1).content[0] > at(n, 0).content[0] + at(n, 0).content[2], n.state()
    do(n, "maximize"), n.still()
    assert at(n, 1).content[2] == 1920
    do(n, "maximize"), n.still()
    assert at(n, 1).content[2] < 1000
    # with tabs the frame stays, for the tabs are on it
    do(n, "tiling tabs"), n.still()
    c = at(n, 1).content
    assert c[0] <= 2 and c[1] > 40 + 10, c


def test_going_on(n):
    open_some(n, 2), n.still()
    do(n, "focus left"), do(n, "focus left")
    assert front(n) == "w0"
    do(n, "set focus_edge around"), do(n, "focus left")
    assert front(n) == "w1"
    do(n, "set focus_edge workspace"), do(n, "focus right"), n.still()
    assert front(n) is None and n.ws == 2, n.ws
    open_some(n, 1, 2)
    do(n, "focus left"), n.still()
    n.until(lambda: front(n) in ("w0", "w1"), "the first workspace")
    # the mouse goes along with the keys, and only with them
    do(n, "set mouse_along on")
    n.go(960, 10)
    if front(n) == "w0":
        do(n, "focus right"), n.go(960, 10)
    do(n, "focus left"), n.still()
    n.until(lambda: front(n) == "w0", "the left one")
    x, y, w, h = n.window("w0").content
    px, py = map(float, n.raw["pointer"])
    assert x <= px < x + w and y <= py < y + h, (px, py)
    # a new window doesn't take the keyboard if it isn't wanted
    do(n, "set new_focus off")
    n.app("shy"), n.still()
    assert front(n) == "w0", n.state()


def test_bar_shows_it(n):
    do(n, "set part_tiling right"), n.still()
    open_some(n, 2)
    n.click(*n.bar("tiling")), n.still()
    n.until(lambda: at(n, 0).w > at(n, 1).w, "the big window")
    n.click(*n.bar("tiling"), RIGHT), n.still()
    n.until(lambda: at(n, 0).w == at(n, 1).w, "halves again")
    # a workspace of the settings
    (n.dir / "home/.config/runewm/config").write_text(NEW + "workspace_tiling = 1 rows\nworkspace_tiling = 2 tabs\n")
    n.until(lambda: at(n, 0).x == at(n, 1).x, "rows")


for test in [test_every_layout, test_the_big_window, test_tabs, test_alone, test_going_on, test_bar_shows_it]:
    test.nest = dict(config=NEW)
