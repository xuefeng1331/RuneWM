"""Asks for the screen the way OBS does, and says what it sees.

    sharer.py <name> <kinds> <cursor mode> [token from last time]

Prints `<name> node 1920x1080`, then `<name> frame <w>x<h> <r,g,b of the middle>` for each picture, and `<name> closed`.
"""
import sys

import gi
gi.require_version("Gst", "1.0")
from gi.repository import Gio, GLib, Gst  # noqa: E402

name, kinds, cursor = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
token = sys.argv[4] if len(sys.argv) > 4 else None
Gst.init(None)
loop = GLib.MainLoop()
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
portal = Gio.DBusProxy.new_sync(bus, 0, None, "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", "org.freedesktop.portal.ScreenCast")
me = bus.get_unique_name()[1:].replace(".", "_")
count = 0


def say(*words):
    print(name, *words, flush=True)


def call(method, signature, args, options, done):
    global count
    count += 1
    options["handle_token"] = GLib.Variant("s", f"t{count}")
    path = f"/org/freedesktop/portal/desktop/request/{me}/t{count}"

    def answered(_c, _s, _p, _i, _n, params):
        bus.signal_unsubscribe(sub)
        code, results = params.unpack()
        if code:
            say("refused", code)
            loop.quit()
        else:
            done(results)
    sub = bus.signal_subscribe(None, "org.freedesktop.portal.Request", "Response", path, None, 0, answered)
    portal.call_sync(method, GLib.Variant(signature, (*args, options)), 0, -1)


def created(results):
    global session
    session = results["session_handle"]
    bus.signal_subscribe(None, "org.freedesktop.portal.Session", "Closed", session, None, 0, lambda *_: (say("closed"), loop.quit()))
    options = {"types": GLib.Variant("u", kinds), "cursor_mode": GLib.Variant("u", cursor), "persist_mode": GLib.Variant("u", 2)}
    if token:
        options["restore_token"] = GLib.Variant("s", token)
    call("SelectSources", "(oa{sv})", (session,), options, lambda _: call("Start", "(osa{sv})", (session, ""), {}, started))


def started(results):
    node, about = results["streams"][0]
    say("token", results.get("restore_token", "none"))
    say("node", "%dx%d" % about["size"], "kind", about["source_type"])
    reply, fds = portal.call_with_unix_fd_list_sync("OpenPipeWireRemote", GLib.Variant("(oa{sv})", (session, {})), 0, -1, None)
    fd = fds.get(reply.unpack()[0])
    global pipe
    pipe = Gst.parse_launch(f"pipewiresrc fd={fd} path={node} always-copy=true ! video/x-raw,format=BGRx ! appsink name=out emit-signals=true sync=false max-buffers=4 drop=true")
    pipe.get_by_name("out").connect("new-sample", sample)
    pipe.set_state(Gst.State.PLAYING)


def sample(sink):
    s = sink.emit("pull-sample")
    form, data = s.get_caps().get_structure(0), s.get_buffer()
    w, h = form.get_int("width")[1], form.get_int("height")[1]
    ok, info = data.map(Gst.MapFlags.READ)
    at = (h // 2 * w + w // 2) * 4
    b, g, r = info.data[at:at + 3]
    say("frame", f"{w}x{h}", f"{r},{g},{b}")
    data.unmap(info)
    return Gst.FlowReturn.OK


call("CreateSession", "(a{sv})", (), {"session_handle_token": GLib.Variant("s", "s")}, created)
loop.run()
