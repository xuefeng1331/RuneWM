"""A small GTK app that prints every event it gets. Odd behaviour is switched on with flags."""

import argparse
import sys
import time

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, Gio, GLib, Gtk  # noqa: E402

a = argparse.ArgumentParser()
a.add_argument("title")
a.add_argument("--fixed", help="WxH that can't be changed")
a.add_argument("--size", default="300x200")
a.add_argument("--least", help="WxH it can't be made smaller than")
a.add_argument("--dialog", action="store_true", help="opens a child window")
a.add_argument("--loose", action="store_true", help="the child window doesn't keep the first one waiting")
a.add_argument("--late", action="store_true", help="the child only says whose it is once it is open")
a.add_argument("--fullscreen", action="store_true")
a.add_argument("--maximized", action="store_true")
a.add_argument("--button", action="store_true", help="a click maximizes it, and the next one goes back")
a.add_argument("--menu", help="x,y in the window where a right-click style menu opens on any click")
a.add_argument("--blink", type=float, help="hides after this many seconds and comes back as long after")
a.add_argument("--grow", help="WxH taken after a second")
a.add_argument("--drag", help="text that can be dragged out of the window")
a.add_argument("--give", help="a list of files that can be dragged out of the window, as addresses")
a.add_argument("--give-slowly", action="store_true", help="and it thinks for half a second before it begins")
a.add_argument("--give-moves", action="store_true", help="those may only be moved")
a.add_argument("--take", action="store_true", help="files can be dropped into the window")
a.add_argument("--drop", action="store_true", help="prints text dropped on it")
a.add_argument("--entry", action="store_true", help="a text box")
a.add_argument("--corner", action="store_true", help="puts the text box into the last corner")
a.add_argument("--rename", help="title to take once open")
a.add_argument("--busy", action="store_true", help="draws all the time, and says how often a second")
a.add_argument("--color", default="#406080")
a.add_argument("--id", help="what its windows call themselves")
args = a.parse_args()


def say(*words):
    print(args.title, *words, flush=True)


def size(text):
    return tuple(map(int, text.split("x")))


def key_name(value):
    return Gdk.keyval_name(value)


def on_activate(app):
    css = Gtk.CssProvider()
    css.load_from_string(f"window {{ background: {args.color}; }} window.child {{ background: #c04040; }}")
    Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), css, 900)
    win = Gtk.ApplicationWindow(application=app, title=args.title)
    if args.fixed:
        win.set_resizable(False)
        box = Gtk.Box()
        box.set_size_request(*size(args.fixed))
        win.set_child(box)
    else:
        win.set_default_size(*size(args.size))
        Gtk.Settings.get_default().props.gtk_cursor_blink = False  # it fades, so no two pictures are the same
        box = Gtk.Entry(valign=Gtk.Align.END if args.corner else Gtk.Align.START, halign=Gtk.Align.END if args.corner else Gtk.Align.FILL) if args.entry else Gtk.DrawingArea(hexpand=True, vexpand=True)
        if args.least:
            box.set_size_request(*size(args.least))
        win.set_child(box)
        if args.entry:
            box.connect("changed", lambda e: say("text", e.get_text()))
        else:
            box.connect("resize", lambda _, w, h: say("size", w, h))
    win.connect("notify::is-active", lambda w, _: say("active", int(w.is_active())))
    win.connect("notify::fullscreened", lambda w, _: say("fullscreen", int(w.is_fullscreen())))
    win.connect("notify::maximized", lambda w, _: say("maximized", int(w.is_maximized())))
    win.connect("close-request", lambda _: say("closing"))

    keys = Gtk.EventControllerKey(propagation_phase=Gtk.PropagationPhase.CAPTURE)
    keys.connect("key-pressed", lambda _, v, *r: say("down", key_name(v)))
    keys.connect("key-released", lambda _, v, *r: say("up", key_name(v)))
    win.add_controller(keys)
    click = Gtk.GestureClick(button=0)
    click.connect("released", lambda g, n, x, y: say("released", g.get_current_button(), round(x), round(y)))
    motion = Gtk.EventControllerMotion()
    motion.connect("enter", lambda _, x, y: say("enter", round(x), round(y)))
    motion.connect("leave", lambda _: say("leave"))
    motion.connect("motion", lambda _, x, y: say("motion", round(x), round(y)))
    wheel = Gtk.EventControllerScroll(flags=Gtk.EventControllerScrollFlags.VERTICAL)
    wheel.connect("scroll", lambda _, dx, dy: say("scroll", dy))
    for c in (click, motion, wheel):
        win.add_controller(c)

    def pressed(g, n, x, y):
        say("pressed", g.get_current_button(), round(x), round(y))
        if args.menu:
            menu = Gio.Menu()
            for i in range(8):
                menu.append(f"entry {i}", f"app.entry{i}")
            pop = Gtk.PopoverMenu(menu_model=menu, has_arrow=False)
            pop.set_parent(win)
            rect = Gdk.Rectangle()
            rect.x, rect.y = map(int, args.menu.split(","))
            pop.set_pointing_to(rect)
            pop.connect("map", lambda _: say("menu open"))
            pop.connect("closed", lambda _: say("menu closed"))
            pop.popup()

    click.connect("pressed", pressed)
    if args.button:
        click.connect("released", lambda *_: win.unmaximize() if win.is_maximized() else win.maximize())
    if args.menu:
        for i in range(8):
            act = Gio.SimpleAction(name=f"entry{i}")
            act.connect("activate", lambda _, __, i=i: say("chose", i))
            app.add_action(act)
    if args.drag:
        source = Gtk.DragSource()
        source.connect("prepare", lambda *_: Gdk.ContentProvider.new_for_value(args.drag))
        source.connect("drag-begin", lambda *_: say("drag begins"))
        source.connect("drag-end", lambda *_: say("drag ends"))
        source.connect("drag-cancel", lambda *_: say("drag cancelled"))
        win.add_controller(source)
    if args.give:
        source = Gtk.DragSource()
        source.connect("prepare", lambda *_: time.sleep(.5 if args.give_slowly else 0) or Gdk.ContentProvider.new_for_bytes("text/uri-list", GLib.Bytes.new(args.give.encode())))
        source.set_actions(Gdk.DragAction.MOVE if args.give_moves else Gdk.DragAction.COPY | Gdk.DragAction.MOVE)
        source.connect("drag-begin", lambda *_: say("drag begins"))
        source.connect("drag-end", lambda _, drag, gone: say("drag ends", drag.get_selected_action().value_nicks, gone))
        source.connect("drag-cancel", lambda *_: say("drag cancelled"))
        win.add_controller(source)
    if args.take:
        target = Gtk.DropTarget.new(Gdk.FileList, Gdk.DragAction.COPY)
        target.connect("enter", lambda *_: say("files come") or Gdk.DragAction.COPY)
        target.connect("leave", lambda *_: say("files leave"))
        target.connect("drop", lambda _, value, x, y: say("got", *sorted(f.get_path() for f in value.get_files())) or True)
        win.add_controller(target)
    if args.drop:
        target = Gtk.DropTarget.new(str, Gdk.DragAction.COPY)
        target.connect("drop", lambda _, value, x, y: say("dropped", value) or True)
        win.add_controller(target)
    if args.fullscreen:
        win.fullscreen()
    if args.maximized:
        win.maximize()
    win.present()

    if args.dialog:
        child = Gtk.Window(title=args.title + " child", transient_for=None if args.late else win, modal=not args.loose)
        child.add_css_class("child")
        child.set_default_size(200, 100)
        typed = Gtk.EventControllerKey()
        typed.connect("key-pressed", lambda _, v, *r: say("child down", key_name(v)))
        child.add_controller(typed)
        if args.late:
            GLib.timeout_add(900, lambda: child.set_transient_for(win))
        GLib.timeout_add(300, lambda: child.present())
    if args.blink:
        GLib.timeout_add(int(args.blink * 1000), lambda: win.set_visible(False))
        GLib.timeout_add(int(args.blink * 2000), lambda: win.set_visible(True))
    if args.rename is not None:
        GLib.timeout_add(200, lambda: win.set_title(args.rename))
    if args.busy:
        drawn = [0]
        def film(_, c, w, h):
            drawn[0] += 1
            c.set_source_rgb(drawn[0] % 2, 0, 0)
            c.paint()
        box.set_draw_func(film)
        box.add_tick_callback(lambda b, _: (b.queue_draw(), True)[-1])
        GLib.timeout_add(500, lambda: (say("frames", drawn[0] * 2), drawn.__setitem__(0, 0), True)[-1])
    if args.grow:
        GLib.timeout_add(1000, lambda: win.set_default_size(*size(args.grow)))


if args.id:
    GLib.set_prgname(args.id)
app = Gtk.Application(flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", on_activate)
app.run([])
