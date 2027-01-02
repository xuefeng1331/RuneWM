"""What is left of a window once it is gone: nothing. An app that just ends doesn't say goodbye to everything it made,
and something may go on holding its picture then. Every window here is 4 MB big, and Mesa keeps all of that in our own memory."""

import random
import time

from fuzz import KNOWN, Client, text
from t_boxes import door
from t_stress import memory

SIZE, TIMES = 1000, 6
TAKES = ("wl_surface", "xdg_toplevel", "xdg_surface")


def picture(c, shm, surface):
    made, _ = c.buffer(shm, SIZE, SIZE)
    c.call(surface, "attach", made, 0, 0), c.call(surface, "damage", 0, 0, SIZE, SIZE), c.call(surface, "commit"), c.sync()


class App:
    """one window, and whatever belongs to it"""
    def __init__(self, n):
        self.c = c = Client(random.Random(1), door(n))
        self.compositor, self.shm, self.base, seat = (c.bind(x) for x in ("wl_compositor", "wl_shm", "xdg_wm_base", "wl_seat"))
        self.surface = self.another()
        self.shell, self.top, pointer = c.new("xdg_surface", 2), c.new("xdg_toplevel", 2), c.new("wl_pointer", 5)
        c.call(self.base, "get_xdg_surface", self.shell, self.surface), c.call(self.shell, "get_toplevel", self.top)
        c.call(seat, "get_pointer", pointer), c.call(self.surface, "commit"), c.sync()
        self.mine = {"wl_surface": self.surface, "xdg_toplevel": self.top, "xdg_surface": self.shell, "wl_seat": seat, "wl_pointer": pointer}

    def another(self):
        new = self.c.new("wl_surface", 4)
        self.c.call(self.compositor, "create_surface", new)
        return new

    def ask(self, name, request):
        """this request, with the window wherever one is wanted"""
        c, made = self.c, self.c.bind(name)
        parts = []
        for a in next(r for r in KNOWN[name].requests if r[0] == request)[3]:
            kind = a["type"]
            parts.append(c.new(a["interface"], c.objects[made][1]) if kind == "new_id" else self.mine.get(a.get("interface"), 0) if kind == "object" else text("x") if kind == "string" else 1)
        c.call(made, request, *parts)


def child(app):
    c, other = app.c, app.another()
    c.call(c.bind("wl_subcompositor"), "get_subsurface", c.new("wl_subsurface", 1), other, app.surface)
    picture(c, app.shm, other)


def menu(app):
    c, other = app.c, app.another()
    place, shell = c.new("xdg_positioner", 2), c.new("xdg_surface", 2)
    c.call(app.base, "create_positioner", place), c.call(place, "set_size", 300, 300), c.call(place, "set_anchor_rect", 0, 0, 9, 9)
    c.call(app.base, "get_xdg_surface", shell, other), c.call(shell, "get_popup", c.new("xdg_popup", 2), app.shell, place)
    c.call(other, "commit"), c.sync(), picture(c, app.shm, other)


def layer(app):
    c, other, shell = app.c, app.another(), app.c.bind("zwlr_layer_shell_v1")
    made, heard, before = c.new("zwlr_layer_surface_v1", 1), [], c.event
    c.event = lambda who, op, body: heard.append(body[:4]) if (who, op) == (made, 0) else before(who, op, body)
    c.call(shell, "get_layer_surface", made, other, 0, 2, text("x"))
    c.call(made, "set_size", 300, 300), c.call(other, "commit"), c.sync()
    c.call(made, "ack_configure", heard[0]), picture(c, app.shm, other)


def test_nothing_stays_behind(n):
    with_window = [(f"{name}.{r[0]}", lambda app, name=name, r=r: app.ask(name, r[0])) for name in sorted(Client(random.Random(1), door(n)).globals) if name in KNOWN
                   for r in KNOWN[name].requests if any(a["type"] == "object" and a.get("interface") in TAKES for a in r[3])
                   and r[0] not in ("get_xdg_surface", "get_subsurface", "get_layer_surface", "get_lock_surface", "get_surface_feedback")]
    assert len(with_window) > 8, with_window
    bad = []
    # the first ones only warm everything up
    for what, more in [("", lambda app: None)] * 2 + [("nothing else", lambda app: None), ("a child", child), ("a menu", menu), ("a layer", layer), *with_window]:
        was = memory(n)
        for _ in range(TIMES):
            app = App(n)
            picture(app.c, app.shm, app.surface), more(app), app.c.sync()
            assert not app.c.error, (what, app.c.error)
            n.until(n.state, "the window"), n.still()
            # like an app that crashes
            app.c.sock.close(), n.until(lambda: not n.state(), "it to go")
        n.still(), time.sleep(.2)
        if what and memory(n) - was > TIMES * 4 / 2:
            bad.append(f"{what}: {memory(n) - was:.0f} MB")
    assert not bad, bad


test_nothing_stays_behind.nest = dict(config="start =\nsnow = off\nanimations = off\n", env={"RUNEWM_SOFTWARE": "1"})
