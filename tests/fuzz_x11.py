"""X11 apps that make no sense: fuzz_x11.py <seed> <seconds>. Every window, size, property and message is a guess."""

import os
import random
import struct
import sys
import time

from Xlib import X, Xatom, display, error
from Xlib.protocol import event

# Its huge windows once filled all memory and swap of a real PC, and took the whole session down with them.
if os.environ.get("RUNEWM_IN_VM") != "1":
    sys.exit("fuzz_x11.py: only inside the virtual PC, it can eat all memory")

seed, seconds = int(sys.argv[1]), float(sys.argv[2])
rng = random.Random(seed)
SIZES = [1, 1, 2, 9, 60, 300, 1920, 5000] * 12 + [32767, 65535]  # one that big, and Xwayland is busy or gone
SIZES = [s for s in SIZES if s <= int(os.environ.get("BIGGEST", 65535))]
PLACES = [-32768, -5000, -1, 0, 1, 700, 1919, 5000, 32767]
NUMBERS = [0, 1, 2, 3, 5, 9, 255, 65535, 2**31 - 1, 2**31, 2**32 - 1]
PROPERTIES = """WM_NAME WM_CLASS WM_HINTS WM_NORMAL_HINTS WM_TRANSIENT_FOR WM_PROTOCOLS WM_WINDOW_ROLE WM_CLIENT_MACHINE WM_STATE
_NET_WM_NAME _NET_WM_PID _NET_WM_STATE _NET_WM_WINDOW_TYPE _NET_WM_WINDOW_OPACITY _NET_WM_USER_TIME _NET_STARTUP_ID _NET_WM_ICON _NET_WM_STRUT _NET_WM_STRUT_PARTIAL
_NET_FRAME_EXTENTS _NET_WM_SYNC_REQUEST_COUNTER _NET_WM_BYPASS_COMPOSITOR _MOTIF_WM_HINTS _GTK_FRAME_EXTENTS WL_SURFACE_SERIAL WL_SURFACE_ID""".split()
MESSAGES = """_NET_WM_STATE _NET_ACTIVE_WINDOW _NET_CLOSE_WINDOW _NET_WM_MOVERESIZE _NET_MOVERESIZE_WINDOW _NET_REQUEST_FRAME_EXTENTS WM_CHANGE_STATE
WM_PROTOCOLS _NET_WM_DESKTOP _NET_CURRENT_DESKTOP WL_SURFACE_ID WL_SURFACE_SERIAL _NET_WM_PING _NET_WM_FULLSCREEN_MONITORS XdndEnter XdndPosition XdndDrop XdndFinished""".split()
VALUES = """_NET_WM_STATE_FULLSCREEN _NET_WM_STATE_MAXIMIZED_VERT _NET_WM_STATE_MAXIMIZED_HORZ _NET_WM_STATE_HIDDEN _NET_WM_STATE_MODAL _NET_WM_STATE_ABOVE
_NET_WM_WINDOW_TYPE_DIALOG _NET_WM_WINDOW_TYPE_MENU _NET_WM_WINDOW_TYPE_DOCK _NET_WM_WINDOW_TYPE_DESKTOP _NET_WM_WINDOW_TYPE_SPLASH _NET_WM_WINDOW_TYPE_TOOLTIP
WM_DELETE_WINDOW WM_TAKE_FOCUS _NET_WM_PING UTF8_STRING STRING ATOM CARDINAL WINDOW""".split()


class App:
    def __init__(self):
        self.d = display.Display()
        self.d.set_error_handler(lambda *_: None)
        self.root, self.wins = self.d.screen().root, []

    def any(self):
        return rng.choice(self.wins) if self.wins and rng.random() < .95 else self.root

    def number(self):
        return rng.choice([rng.choice(NUMBERS), rng.randrange(2**32), self.any().id, self.d.get_atom(rng.choice(VALUES)), rng.choice(PLACES) & 0xffffffff])

    def window(self):
        parent = self.any() if rng.random() < .1 else self.root
        w = parent.create_window(rng.choice(PLACES), rng.choice(PLACES), rng.choice(SIZES), rng.choice(SIZES), rng.choice([0, 0, 9]), X.CopyFromParent,
                                 override_redirect=rng.random() < .3, background_pixel=rng.randrange(1 << 24))
        self.wins.append(w)
        if rng.random() < .8:
            w.map()

    def property(self):
        w, bits = self.any(), rng.choice([8, 16, 32, 32, 32])
        if rng.random() < .2:  # in a circle, or its own parent
            return w.change_property(Xatom.WM_TRANSIENT_FOR, Xatom.WINDOW, 32, [self.any().id])
        many = rng.choice([0, 1, 2, 5, 18, 40])
        data = bytes(rng.randrange(256) for _ in range(many)) if bits == 8 else [self.number() & ((1 << bits) - 1) for _ in range(many)]
        w.change_property(self.d.get_atom(rng.choice(PROPERTIES)), self.d.get_atom(rng.choice(VALUES[-5:])), bits, data, rng.choice([X.PropModeReplace, X.PropModeAppend]))

    def popup(self):
        """what a game under Wine lays over itself, or over something else"""
        w, a = self.any(), self.d.get_atom
        if w == self.root:
            return
        w.set_wm_class("x", rng.choice(["steam_app_1", "steam_app_1", "game.exe", "x"]))
        w.change_property(a("_MOTIF_WM_HINTS"), a("_MOTIF_WM_HINTS"), 32, [3, 36, rng.choice([0, 0, 0, 1]), 0, 0])
        w.change_property(a("_NET_WM_WINDOW_OPACITY"), Xatom.CARDINAL, 32, [rng.choice([0, 0x01010101, 0x99999999, 2**32 - 1])])
        w.change_property(Xatom.WM_TRANSIENT_FOR, Xatom.WINDOW, 32, [self.any().id])
        if rng.random() < .8:
            w.unmap(), w.map()

    def message(self):
        w = self.any()
        data = [self.number() for _ in range(5)]
        if rng.random() < .5:
            data[0], data[1] = rng.randrange(4), self.d.get_atom(rng.choice(VALUES))
        ev = event.ClientMessage(window=w, client_type=self.d.get_atom(rng.choice(MESSAGES)), data=(32, struct.unpack("5i", struct.pack("5I", *data))))
        self.root.send_event(ev, event_mask=X.SubstructureRedirectMask | X.SubstructureNotifyMask)

    def move(self):
        what = {"x": rng.choice(PLACES), "y": rng.choice(PLACES), "width": rng.choice(SIZES), "height": rng.choice(SIZES), "border_width": rng.choice([0, 5]), "stack_mode": rng.randrange(5)}
        self.any().configure(**dict(rng.sample(sorted(what.items()), rng.randrange(1, 7))))

    def shuffle(self):
        w = self.any()
        if w != self.root:
            rng.choice([w.map, w.unmap, w.unmap, w.map, lambda: w.reparent(self.any(), 5, 5), lambda: w.change_attributes(override_redirect=rng.random() < .5)])()

    def grab(self):
        w = self.any()
        rng.choice([lambda: w.set_input_focus(rng.randrange(3), X.CurrentTime), lambda: w.set_selection_owner(rng.choice([Xatom.PRIMARY, self.d.get_atom("CLIPBOARD"), self.d.get_atom("XdndSelection")]), X.CurrentTime),
                    lambda: w.convert_selection(self.d.get_atom("CLIPBOARD"), self.d.get_atom(rng.choice(VALUES)), self.d.get_atom("WM_NAME"), X.CurrentTime),
                    lambda: w.warp_pointer(rng.choice(PLACES), rng.choice(PLACES))])()

    def gone(self):
        if self.wins:
            self.wins.pop(rng.randrange(len(self.wins))).destroy()


def life():
    global asked
    app = App()
    ways = {"window": 4, "popup": 4, "property": 8, "message": 6, "move": 5, "shuffle": 4, "grab": 2, "gone": 1}
    ways = {k: v for k, v in ways.items() if k in os.environ.get("ONLY", " ".join(ways))}
    for _ in range(rng.randrange(5, 60)):
        asked += 1
        try:
            getattr(app, rng.choices(list(ways), list(ways.values()))[0])()
        except (struct.error, OverflowError, error.XError):
            pass  # python wouldn't send that one
        if rng.random() < .1:
            app.d.sync()
    app.d.sync()
    app.d.close() if rng.random() < .7 else app.d.display.socket.close()


end, lives, asked = time.time() + seconds, 0, 0
while time.time() < end:
    lives += 1
    try:
        life()
    except (error.ConnectionClosedError, error.DisplayError, OSError):
        time.sleep(.2)  # Xwayland had enough, there will be a new one
print(f"note: seed {seed}: {lives} X11 apps did {asked} things")
