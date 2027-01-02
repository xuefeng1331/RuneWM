"""Next to another desktop: programs find the same passwords as over there, so nobody has to log in again."""

import http.server
import re
import subprocess
import threading
import time
from pathlib import Path


def ours(n):
    n.until(lambda: "bus " in n.msg("state"), "the bus")
    return n.env | {"DBUS_SESSION_BUS_ADDRESS": re.search(r"^bus (\S+)$", n.msg("state"), re.M)[1]}


def ask(env, *words, given=None):
    return subprocess.run(words, env=env, input=given, capture_output=True, text=True, timeout=10)


# the real GNOME keyring on the usual bus of the test, with a home of its own, as the other desktop has it
def keyring(n):
    kid = subprocess.Popen(["gnome-keyring-daemon", "--unlock", "--foreground", "--components=secrets"], env=n.env,
                           stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    kid.stdin.write(b"test"), kid.stdin.close()
    n.kids.append(kid)
    listed = lambda: "org.freedesktop.secrets" in ask(n.env, "busctl", "--user", f"--address={n.env['DBUS_SESSION_BUS_ADDRESS']}", "list").stdout
    n.until(listed, "the keyring")


def test_same_passwords(n):
    here = ours(n)
    assert here["DBUS_SESSION_BUS_ADDRESS"] != n.env["DBUS_SESSION_BUS_ADDRESS"]
    # stored on one side, read on the other, both ways
    for a, b, what in [(n.env, here, "there"), (here, n.env, "here")]:
        out = ask(a, "secret-tool", "store", "--label=test", "where", what, given=f"from {what}")
        assert out.returncode == 0, out.stderr
        out = ask(b, "secret-tool", "lookup", "where", what)
        assert out.stdout == f"from {what}", out
    # errors come through as well
    out = ask(here, "gdbus", "call", "--session", "--dest", "org.freedesktop.secrets", "--object-path", "/nothing", "--method", "org.example.No")
    assert out.returncode and "Error" in out.stderr, out


def before_the_wm(n):
    keyring(n)


test_same_passwords.nest = {"beside": True, "before": before_the_wm}


def test_browser_stays_logged_in(n):
    """A real Chromium with a profile of its own logs in to a site over there, comes here, and goes back."""
    if not Path("/usr/bin/chromium").exists():
        return print("Chromium isn't installed")
    seen = []

    class Site(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            if self.path == "/":
                seen.append(self.headers.get("Cookie"))
            self.send_response(200)
            self.send_header("Set-Cookie", "login=yes; Max-Age=999999")
            self.end_headers()
            self.wfile.write(b"hello")

        def log_message(self, *_):
            pass

    site = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=site.serve_forever, daemon=True).start()

    def visit(env, desktop):
        visits = len(seen)
        browser = n.spawn(["/usr/bin/chromium", "--ozone-platform=wayland", "--no-first-run", f"--user-data-dir={n.dir}/home/profile",
                           f"http://127.0.0.1:{site.server_port}/"], **env, XDG_CURRENT_DESKTOP=desktop)
        n.until(lambda: len(seen) > visits, f"a visit from {desktop}", 20)
        time.sleep(1)
        browser.terminate()
        browser.wait(10)
        return seen[-1]

    n.expected += ["chromium", "ERROR:"]
    here = {k: v for k, v in ours(n).items() if k == "DBUS_SESSION_BUS_ADDRESS"}
    assert visit({}, "Hyprland") is None
    assert visit({}, "Hyprland") == "login=yes", "it doesn't even stay logged in over there"
    assert visit(here, "RuneWM") == "login=yes", "logged out on the way here"
    assert visit({}, "Hyprland") == "login=yes", "logged out on the way back"


test_browser_stays_logged_in.needs = ["chromium"]
test_browser_stays_logged_in.nest = {"beside": True, "before": before_the_wm}
