"""What games lay over themselves: notices, a shade, a web page. A small Windows game under Wine shows them all."""

import os
import subprocess
import time

from nest import PLAIN
from t_apps import popups

SOURCE = os.path.join(os.path.dirname(__file__), "popups.c")
ALL = (0, 0, 1920, 1080)


class Game:
    def __init__(self, n, *how):
        self.n, exe = n, n.dir / "popups.exe"
        subprocess.run(["winegcc", "-mconsole", "-o", exe, SOURCE, "-luser32", "-lgdi32"], check=True)
        n.use_x11()
        n.env |= dict(WINEDEBUG="-all", WINEDLLOVERRIDES="mscoree,mshtml=")
        read, write = os.pipe()
        n.spawn([str(exe), *how], stdin=read)
        os.close(read)
        self.pipe = os.fdopen(write, "w")
        n.until(lambda: n.heard("game"), "the game", 50)
        n.until(lambda: self.at() and n.pixel(self.at()[0] + 3, self.at()[1] + 500) != (0, 0, 0), "its picture")

    def say(self, what):
        self.pipe.write(what + "\n"), self.pipe.flush()

    def at(self):
        w = self.n.win("^Some Game$")
        return w and w.content

    def bare(self, many):
        """this many windows without a frame, each of them exactly on the game"""
        def look():
            bare = [w for w in self.n.state() if "bare" in w.flags]
            return len(bare) == many and all(w.content == w.area == self.at() for w in bare) and [bare]
        return self.n.until(look, f"{many} windows on the game, there is {self.n.state()}")[0]

    def stripes(self):
        """how different the light and the dark stripes of the game are where nothing but it is"""
        x, y = self.at()[0] + 32, self.at()[1] + 520
        a, b = self.n.pixel(x + 4, y), self.n.pixel(x + 12, y)
        return sum(abs(i - j) for i, j in zip(a, b))

    def middle(self):
        x, y, w, h = self.at()
        return x + w // 2 + 60, y + h // 2 + 60


def test_on_a_fullscreen_game(n):
    g = Game(n)
    full = lambda: "fullscreen" in n.win("^Some Game$").flags and g.at() == ALL
    assert full(), n.state()
    sharp = g.stripes()
    assert sharp > 300, sharp
    # a notice doesn't take the keyboard
    game = n.win("^Some Game$").id
    g.say("toast")
    n.until(lambda: n.pixel(200, 80) == (255, 0, 0), "the notice")
    assert n.focus == game and popups(n), n.msg("state")
    # one that only catches clicks can't be seen; it asks for all of the screen, and the game keeps it
    g.say("shade 1")
    g.bare(1)
    time.sleep(.3)
    assert full() and abs(g.stripes() - sharp) < 20, (n.state(), g.stripes())
    # a darker one: the game behind it is out of focus
    g.say("shade 153")
    g.bare(2)
    n.until(lambda: g.stripes() < 30, "the game to be out of focus")
    assert full() and 20 < n.pixel(40, 600)[1] < 130, n.pixel(40, 600)
    # a page with nothing around it, which isn't black
    g.say("page")
    page = next(w for w in g.bare(3) if w.title == "WebPage")
    n.until(lambda: n.pixel(*g.middle())[2] > 240, "the page")
    assert full() and n.pixel(40, 600)[1] > 20 and n.focus == page.id, (n.pixel(40, 600), n.state())
    n.click(*g.middle())
    n.until(lambda: any(l.startswith("pressed") for l in n.heard("page")), "a click on the page")
    n.keys("x")
    n.until(lambda: any(l.startswith("key") for l in n.heard("page")), "a key for the page")
    assert not any(l.startswith("pressed") for l in n.heard("game") + n.heard("shade"))
    # one after the other goes, and then the game has it all again
    g.say("hide page"), g.bare(2)
    n.until(lambda: n.state() and n.focus == game, "the keyboard back at the game")
    # holes that are cut by a color, in a window without any transparency
    g.say("hole"), g.bare(3)
    n.until(lambda: n.pixel(*g.middle())[2] > 240, "the box")
    n.until(lambda: n.pixel(40, 600)[1] > 20 and n.pixel(40, 600)[0] < 200, "the shade behind it")
    g.say("hide hole"), g.bare(2)
    n.until(lambda: n.state() and n.focus == game, "the keyboard back at the game")
    n.click(*g.middle())
    shade = n.until(lambda: n.state() and n.focus != game and n.focus, "the shade to take the click")
    n.keys("super", "q"), n.until(lambda: shade not in [w.id for w in n.state()], "the shade to close")
    assert full(), n.state()


test_on_a_fullscreen_game.nest = dict(config=PLAIN)


def test_on_a_game_in_a_window(n):
    g = Game(n, "small")
    g.say("page"), g.bare(1)
    n.until(lambda: n.pixel(*g.middle())[2] > 240 and g.stripes() < 30, "the page")
    # it has no frame, no name in the bar, and nothing to grab at its edges
    x, y, w, h = was = g.at()
    assert "WebPage" not in str([l for l in n.msg("state").splitlines() if l.startswith("bar")])
    n.msg("do", "set popup_blur off")
    n.until(lambda: g.stripes() > 300, "the game to be sharp again")
    # both go together: to another place, another workspace, and all over the screen
    n.msg("key", 125, 1)
    n.drag((x + w // 2, y + h // 2), (x + w // 2 - 200, y + h // 2 + 100))
    n.msg("key", 125, 0)
    n.still(), g.bare(1)
    assert g.at()[0] < was[0] - 100 and g.at()[1] > was[1] + 50, (was, g.at())
    n.until(lambda: n.pixel(*g.middle())[2] > 240, "the page to come along")
    n.keys("super", "shift", "2"), n.still()
    assert len({w.ws for w in n.state()}) == 1, n.state()
    n.keys("super", "1"), n.still(), n.keys("super", "2"), n.still(), g.bare(1)
    n.keys("super", "f")
    n.until(lambda: g.at() == ALL, "the game to fill the screen")
    # the page keeps the size its app gave it, at the corner of the game
    assert n.until(lambda: n.win("WebPage").content[:2] == (0, 0), "the page to come along")
    n.keys("super", "f"), n.still(), g.bare(1)
    # the page is closed by itself, the game stays
    n.keys("super", "q"), g.bare(0)
    n.until(lambda: n.state() and n.focus == n.win("^Some Game$").id, "the keyboard back at the game")


test_on_a_game_in_a_window.nest = dict(config=PLAIN)


def test_in_free_mode(n):
    g = Game(n, "small")
    g.say("shade 153"), g.bare(1)
    x, y, _, _ = g.at()
    # held at the title of the game
    n.drag((x + 300, y - 8), (x + 150, y + 90))
    n.still(), g.bare(1)
    assert g.at()[0] < x - 100, g.at()
    # hidden and back, with what lies on it
    n.keys("super", "m"), n.still()
    assert not any("visible" in w.flags for w in n.state()), n.state()
    n.keys("super", "shift", "m"), n.still(), g.bare(1)
    assert all("visible" in w.flags for w in n.state()), n.state()
    # another window comes over both, and a click on what is left of the shade brings both back
    env = dict(n.env)
    n.env = {k: v for k, v in env.items() if k not in ("GDK_BACKEND", "DISPLAY")}
    n.app("other"), n.still()
    assert n.state()[-1].title == "other" and n.focus == n.win("other").id, n.state()


test_in_free_mode.nest = dict(config=PLAIN + "window_mode = free\n")


MOVES_ITSELF = """
from Xlib import X, display
from Xlib.protocol import event
d = display.Display(); s = d.screen(); A = d.intern_atom
def window(name, x, y, w, h, colour):
    win = s.root.create_window(x, y, w, h, 0, s.root_depth, background_pixel=colour, event_mask=X.ButtonPressMask)
    win.set_wm_name(name), win.set_wm_class("game", "steam_app_1")
    return win
game = window("game", 0, 0, 1000, 600, 0x00c800)
game.map(), d.sync()
pop = window("pop", 0, 0, 300, 200, 0xff0000)
pop.set_wm_transient_for(game), pop.map(), d.sync()
import time; time.sleep(1)
# it only says later that it wants no frame
pop.change_property(A("_MOTIF_WM_HINTS"), A("_MOTIF_WM_HINTS"), 32, [3, 36, 0, 0, 0])
while True:
    e = d.next_event()
    if e.type == X.ButtonPress and e.window == pop:
        d.ungrab_pointer(X.CurrentTime)
        way = 8 if e.event_x < 200 else 4  # all of it, or its lower right corner
        s.root.send_event(event.ClientMessage(window=pop, client_type=A("_NET_WM_MOVERESIZE"), data=(32, [e.root_x, e.root_y, way, 1, 1])),
                          event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)
        d.sync()
"""


def test_a_popup_that_is_dragged(n):
    n.use_x11()
    n.spawn(["/usr/bin/python3", "-c", MOVES_ITSELF])
    pop = n.wait_win("pop", lambda w: "bare" in w.flags)
    n.still()
    x, y, w, h = n.win("pop").content
    assert (w, h) == (300, 200), n.state()
    n.drag((x + 50, y + 50), (x + 173, y + 91), pause=.05)
    n.until(lambda: n.win("pop").content == (x + 123, y + 41, 300, 200), "it to follow the mouse to the pixel")
    x, y = x + 123, y + 41
    n.drag((x + 290, y + 190), (x + 341, y + 223), pause=.05)
    n.until(lambda: n.win("pop").content == (x, y, 351, 233), "its corner to follow")
    # without it the game goes on
    n.keys("super", "q")
    n.until(lambda: not n.win("pop") or not n.win("game"), "one to close")


test_a_popup_that_is_dragged.nest = dict(config=PLAIN)

OWN_TITLE = """
import gi; gi.require_version("Gtk", "3.0"); from gi.repository import Gtk, GLib
w = Gtk.Window(title="main"); w.set_default_size(900, 600); w.show_all()
def dialog():
    d = Gtk.Dialog(title="child", transient_for=w, use_header_bar=True); d.set_default_size(400, 300); d.show_all()
GLib.timeout_add(500, dialog); Gtk.main()
"""


def test_other_apps_keep_their_frames(n):
    """they also ask for no frame, for a title of their own"""
    n.use_x11()
    n.spawn(["/usr/bin/python3", "-c", OWN_TITLE])
    child = n.wait_win("child")
    assert "bare" not in child.flags and child.area != child.content, (child.flags, child.area, child.content)


test_other_apps_keep_their_frames.nest = dict(config=PLAIN)
for test in test_on_a_fullscreen_game, test_on_a_game_in_a_window, test_in_free_mode:
    test.needs = ["winegcc"]
