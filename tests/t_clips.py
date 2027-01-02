"""What was copied before: remembered only if wanted, and never what is secret."""
import subprocess
import time

from t_overview import NEW, do

ON = NEW + "clips = 5\nrepeat_delay = 1000\n"


def copy(n, text, *more):
    n.spawn(["wl-copy", *more, "--", text])
    n.until(lambda: paste(n) == text, f"{text!r} to be copied")


def paste(n):
    return subprocess.run(["wl-paste", "-n"], env=n.env, capture_output=True, text=True, timeout=10).stdout


def texts(n):
    return [t[2:] for _, _, t in n.menu()[1:]]


def opened(n):
    do(n, "clipboard"), n.until(n.menu, "the list"), n.still()


def test_history(n):
    for text in "first", "two\nlines", "https://rune.example/a", "first":
        copy(n, text), time.sleep(.15)
    n.keys("super", "v"), n.still()
    assert [t.strip() for t in texts(n)] == ["first", "https://rune.example/a", "two lines 2 lines", "Forget all of it"], n.menu()
    # an older one is in the clipboard again, whole, and comes first from now on
    n.keys("down"), n.keys("down"), n.keys("enter"), n.still()
    n.until(lambda: paste(n) == "two\nlines", "the older one")
    n.app("a", "--entry"), n.keys("ctrl", "v"), n.hears("a", "text two")
    opened(n)
    assert texts(n)[0].startswith("two lines"), n.menu()
    # typing looks for it, also in what can't be seen
    for c in "rune":
        n.keys(c)
    assert len(texts(n)) == 1 and "rune.example" in texts(n)[0], n.menu()
    n.keys("delete"), n.still()
    assert not texts(n), n.menu()
    for _ in "rune":
        n.keys("backspace")
    assert len(texts(n)) == 3, n.menu()
    # only as many as wanted
    n.keys("esc")
    for i in range(8):
        copy(n, f"number {i}"), time.sleep(.12)
    opened(n)
    assert [t.strip() for t in texts(n)][:-1] == [f"number {i}" for i in (7, 6, 5, 4, 3)], n.menu()
    n.keys("up"), n.keys("enter"), n.still()
    assert not texts(n), n.menu()
    n.keys("esc")


def test_secrets(n):
    copy(n, "hello"), time.sleep(.2)
    # as a password manager does it, with a sign that says so
    n.spawn(["/usr/bin/python3", "-c", SECRET])
    n.until(lambda: paste(n) == "hunter2", "the password")
    time.sleep(.3), opened(n)
    assert not any("hunter2" in t for t in texts(n)) and "hello" in texts(n)[0], n.menu()
    n.keys("esc")
    # a picture isn't text, and something endless is given up
    png = n.dir / "x.png"
    subprocess.run(["magick", "-size", "9x9", "xc:red", str(png)], check=True)
    n.spawn(["sh", "-c", f"wl-copy -t image/png < {png}"]), time.sleep(.3)
    opened(n)
    assert len(texts(n)) == 2, n.menu()


def test_the_app_is_gone(n):
    n.app("a", "--entry"), n.keys("x"), n.keys("y"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    n.until(lambda: paste(n) == "xy", "the copy"), time.sleep(.2)
    do(n, "close"), n.until(lambda: not n.state(), "the window to go")
    # its window is gone before the app is
    n.until(lambda: n.kids[-1].poll() is not None, "the app to end"), time.sleep(.3)
    n.until(lambda: paste(n) == "xy", "the text that is left")
    n.app("b", "--entry"), n.keys("ctrl", "v"), n.hears("b", "text xy")


def test_gone_at_once(n):
    # it answers once, and that was us
    n.spawn(["wl-copy", "-o", "in a hurry"]), time.sleep(.6)
    assert paste(n) == "in a hurry"
    # an older text that is forgotten says nothing about the newest
    copy(n, "older"), time.sleep(.15)
    n.app("a", "--entry"), n.keys("x"), n.keys("y"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    n.until(lambda: paste(n) == "xy", "the copy"), time.sleep(.2), opened(n)
    n.keys("down"), n.keys("delete"), n.still()
    assert not any("older" in t for t in texts(n)) and "xy" in texts(n)[0], n.menu()
    n.keys("esc"), n.still(), do(n, "close"), n.until(lambda: not n.state(), "the window to go"), time.sleep(.3)
    assert paste(n) == "xy"
    # off forgets all of it, not only from now on
    do(n, "set clips 0"), do(n, "set clips 5"), opened(n)
    assert not texts(n), n.menu()


def test_off(n):
    copy(n, "hello"), opened(n)
    assert len(texts(n)) == 1 and "Remember what I copy" in texts(n)[0], n.menu()
    n.keys("enter"), n.still()
    assert n.msg("get", "clips").strip() == "50" and not texts(n), n.menu()
    n.keys("esc"), copy(n, "from now on"), time.sleep(.2), opened(n)
    assert "from now on" in texts(n)[0], n.menu()


SECRET = """
import gi
gi.require_version("Gdk", "4.0"); gi.require_version("Gtk", "4.0")
from gi.repository import Gdk, Gtk, GLib
app = Gtk.Application()
def start(app):
    win = Gtk.ApplicationWindow(application=app, title="keys"); win.present()
    parts = [Gdk.ContentProvider.new_for_bytes("text/plain;charset=utf-8", GLib.Bytes.new(b"hunter2")), Gdk.ContentProvider.new_for_bytes("x-kde-passwordManagerHint", GLib.Bytes.new(b"secret"))]
    GLib.timeout_add(400, lambda: Gdk.Display.get_default().get_clipboard().set_content(Gdk.ContentProvider.new_union(parts)) and False)
app.connect("activate", start); app.run()
"""

for test in [test_gone_at_once, test_history, test_secrets, test_the_app_is_gone]:
    test.nest = dict(config=ON)
test_off.nest = dict(config=NEW + "repeat_delay = 1000\n")
