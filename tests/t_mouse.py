"""Everything done with the mouse: step 4 of the plan."""

from nest import LEFT, MIDDLE, RIGHT


def by(wins):
    return {w.title: w for w in wins}


def cell(x, y):
    return x * 10 + 5, y * 20 + 10


def test_events_land_where_the_pointer_is(n):
    n.app("a")
    b = n.app("b")
    b = by(n.settle())["b"]
    x, y = (b.x + 1) * 10, (b.y + 1) * 20
    n.click(x + 57, y + 33)
    n.hears("b", "pressed 1 57 33"), n.hears("b", "released 1 57 33")
    n.msg("axis", 1)
    n.hears("b", "scroll 1.0")
    n.click(300, 300, RIGHT)
    n.hears("b", "leave"), n.hears("a", "pressed 3 290 260")
    assert not any(l.startswith("pressed 3") for l in n.heard("b"))


def test_focus_follows_the_mouse(n):
    w = {t: n.app(t) for t in "ab"}
    n.settle()
    n.go(300, 300)
    n.hears("a", "active 1")
    n.go(1500, 300)
    n.hears("b", "active 1", len(n.heard("b")) - 3)
    # it only follows a mouse that moves
    n.keys("super", "left")
    n.state()
    assert n.focus == w["a"].id
    n.go(1510, 300)
    n.state()
    assert n.focus == w["a"].id, "moving inside the same window must not take the focus back"


def test_title_buttons(n):
    n.app("t")
    t = by(n.settle())["t"]
    # tiles have none: this is a click on the title, and nothing else
    n.click(*cell(t.x + t.w - 1 - 2, t.y))
    assert by(n.settle())["t"].flags == {"visible"}, n.state()
    n.keys("super", "q"), n.until(lambda: not n.win("^t$"), "t to close")
    n.msg("do", "set window_mode free")
    for t in "abc":
        n.app(t)
    n.settle()
    n.keys("super", "m"), n.keys("super", "m")
    a = by(n.settle())["a"]
    end = a.x + a.w - 1
    n.click(*cell(end - 5, a.y))
    assert "maximized" in by(n.settle())["a"].flags
    n.click(*cell(191 - 5, 1))
    assert "maximized" not in by(n.settle())["a"].flags
    n.click(*cell(end - 8, a.y))
    assert "a" not in by(n.settle())
    n.keys("super", "shift", "m")
    a = by(n.settle())["a"]
    n.click(*cell(a.x + a.w - 1 - 2, a.y))
    n.hears("a", "closing")
    n.until(lambda: not n.win("^a$"), "a to close")
    b = by(n.settle())["b"]
    n.click(*cell(b.x + 4, b.y), MIDDLE)
    n.until(lambda: not n.win("^b$"), "b to close")
    # the presses were ours
    assert not any("pressed" in l for t in "abc" for l in n.heard(t))


def test_drag_a_border(n):
    for t in "abc":
        n.app(t)
    w = by(n.settle())
    n.drag(cell(95, 20), cell(119, 20))
    w = by(n.settle())
    assert w["a"].w == 120 and w["b"].x == w["c"].x == 120, w
    n.drag(cell(120, 10), cell(60, 10))  # from the other side
    w = by(n.settle())
    assert w["b"].x == 60, w
    edge = w["b"].y + w["b"].h - 1
    n.drag(cell(150, edge), cell(150, edge + 10))
    w2 = by(n.settle())
    assert w2["b"].h == w["b"].h + 10, w2
    # far past the end it stops at the smallest size
    n.drag(cell(60, 20), cell(191, 20))
    w = by(n.settle())
    assert w["b"].w >= 12, w


def test_move_a_tile(n):
    for t in "abc":
        n.app(t)
    w = by(n.settle())
    n.go(*cell(10, 1))
    n.msg("button", LEFT, 1)
    n.go(*cell(40, 20))
    held = by(n.settle())
    assert "floating" in held["a"].flags and held["b"].x == 0, held
    n.go(*cell(3, 40))  # left side of c
    n.msg("button", LEFT, 0)
    w = by(n.settle())
    assert "floating" not in w["a"].flags and w["a"].x == 0 and w["c"].x == w["a"].w and w["a"].y == w["c"].y, w
    # onto a workspace number
    n.drag(cell(w["b"].x + 5, w["b"].y), cell(3 + 4 * 3 + 1, 0))
    assert set(by(n.settle())) == {"a", "c"}
    assert n.win("^b$").ws == 5 and "floating" not in n.win("^b$").flags


def test_super_drag(n):
    n.app("a")
    n.app("b")
    n.keys("super", "alt", "space")
    b = by(n.settle())["b"]
    n.msg("key", 125, 1)
    n.drag(b.middle, (b.middle[0] - 200, b.middle[1] - 100))
    m = by(n.settle())["b"]
    assert (m.x, m.y) == (b.x - 20, b.y - 5), (b, m)
    corner = cell(m.x + m.w - 4, m.y + m.h - 4)
    n.drag(corner, (corner[0] + 100, corner[1] + 40), RIGHT)
    r = by(n.settle())["b"]
    assert (r.x, r.y, r.w, r.h) == (m.x, m.y, m.w + 10, m.h + 2), r
    corner = cell(m.x + 2, m.y + 3)
    n.drag(corner, (corner[0] - 50, corner[1] - 40), RIGHT)
    s = by(n.settle())["b"]
    assert (s.x, s.y, s.w, s.h) == (r.x - 5, r.y - 2, r.w + 5, r.h + 2), s
    n.msg("key", 125, 0)
    assert not any("pressed" in l for l in n.heard("b"))
    n.until(lambda: n.win("^b$").drawn == ((s.w - 2) * 10, (s.h - 2) * 20), "b to draw its new size")


def test_floating_stays_reachable(n):
    n.app("a", "--fixed", "300x200")
    a = by(n.settle())["a"]
    for target in [(-500, 500), (3000, 500), (900, -900), (900, 3000)]:
        a = by(n.settle())["a"]
        n.drag(cell(a.x + a.w // 2 - 4, a.y), target)
        a = by(n.settle())["a"]
        assert a.y >= 1 and a.y < 54 and a.x + a.w >= 4 and a.x <= 188, a


def test_bar(n):
    n.app("a")
    n.click(*n.bar("workspace3"))
    n.settle()
    assert n.ws == 4
    n.msg("axis", 1)
    n.settle()
    assert n.ws == 5
    for _ in range(9):
        n.msg("axis", -1)
    n.settle()
    assert n.ws == 1
    n.go(500, 500)
    n.msg("key", 125, 1)
    n.msg("axis", 1)
    n.msg("key", 125, 0)
    n.settle()
    assert n.ws == 2 and not any("scroll" in l for l in n.heard("a"))


def test_window_dies_while_dragged(n):
    n.app("a")
    n.app("b")
    b = by(n.settle())["b"]
    n.go(*cell(b.x + 5, b.y))
    n.msg("button", LEFT, 1)
    n.go(700, 700)
    n.apps["b"].kill()
    n.until(lambda: not n.win("^b$"), "b to go")
    n.go(800, 800)
    n.msg("button", LEFT, 0)
    n.click(300, 300)
    n.hears("a", "pressed 1 290 260")
