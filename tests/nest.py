"""A RuneWM nobody sees, with its own home, session bus and runtime folder, driven through `runewm msg`.

The system tools that could reach the real session are replaced by stubs that do nothing. There are only a few harmless
apps to start, and no system bus: tests press keys at random, and must never start or change anything real.
"""

import os, socket
import re
import shutil
import signal
import socket
import subprocess
import tempfile
import time
from pathlib import Path

from cage import LEASH

ROOT = Path(__file__).resolve().parent.parent
BINARY = Path(os.environ.get("RUNEWM", ROOT / "target/debug/runewm"))
STUBS = "pkexec sudo playerctl hyprlock systemctl loginctl nmcli wpctl pactl notify-send xdg-open hyprctl reboot poweroff shutdown fcitx5 kitty chromium dolphin btop pavucontrol nm-connection-editor blueman-manager".split()

KEYS = {name: code for code, name in enumerate("esc 1 2 3 4 5 6 7 8 9 0 minus equal backspace tab q w e r t y u i o p "
        "leftbrace rightbrace enter ctrl a s d f g h j k l semicolon apostrophe grave shift backslash z x c v b n m "
        "comma dot slash rightshift kpasterisk alt space".split(), 1)}
KEYS |= dict(super=125, up=103, left=105, right=106, down=108, pageup=104, pagedown=109, sysrq=99, delete=111, home=102, end=107,
             f1=59, f2=60, f4=62, capslock=58, mute=113, volumedown=114, volumeup=115, brightnessdown=224, brightnessup=225)
LEFT, RIGHT, MIDDLE = 272, 273, 274


# stands in for the program that checks the password, which is "runes"
PAM = """#!/bin/sh
echo start >> ASKED
[ -e ASKED.closed ] && { echo "tell The account is locked"; echo "no Authentication failure"; exit; }
echo "ask secret Password: "
IFS= read -r word || exit
printf '%s\\n' "$word" >> ASKED
case "$word" in
    runes) echo "ok" ;;
    slow) sleep .6; echo "no Authentication failure" ;;
    late) sleep 1; echo ok ;;
    locked) echo "tell The account is locked due to 3 failed logins."; echo "tell (9 minutes left to unlock)"; echo "no Authentication failure" ;;
    code) echo "ask plain Code from your phone: "; IFS= read -r word; [ "$word" = 42 ] && echo ok || echo "no Authentication failure" ;;
    gone) exit ;;
    *) echo "no Authentication failure" ;;
esac
"""

# polkit's own helper, as far as RuneWM can tell
KIT = """#!/bin/sh
IFS= read -r cookie
echo "start $1 $cookie" >> ASKED
echo "PAM_PROMPT_ECHO_OFF Password: "
IFS= read -r word || { echo "left $cookie" >> ASKED; exit; }
printf '%s\\n' "$word" >> ASKED
case "$word" in
    runes) echo SUCCESS ;;
    late) sleep 1; echo SUCCESS ;;
    code) echo "PAM_PROMPT_ECHO_ON Code: "; IFS= read -r word; [ "$word" = 42 ] && echo SUCCESS || echo FAILURE ;;
    locked) echo 'PAM_ERROR_MSG The account is \\"locked\\"'; echo FAILURE ;;
    gone) exit ;;
    *) echo FAILURE ;;
esac
"""


class Service:
    """What runewm-login says and hears, played by a test."""
    def __init__(self, line):
        self.line, self.rest = line, ""
        self.line.settimeout(8)

    def hear(self, start=""):
        """the next thing it wants, and which try that belongs to"""
        while "\n" not in self.rest:
            got = self.line.recv(4096).decode()
            assert got, "the login screen is gone"
            self.rest += got
        line, self.rest = self.rest.split("\n", 1)
        word, number, *more = line.split(" ", 2)
        assert word == start or not start, f"{line!r} instead of {start}"
        return int(number), more[0] if more else ""

    def quiet(self, seconds=.3):
        """nothing more comes"""
        self.line.settimeout(seconds)
        try:
            self.rest += self.line.recv(4096).decode()
        except TimeoutError:
            pass
        self.line.settimeout(8)
        return not self.rest

    def say(self, number, what):
        self.line.sendall(f"{number} {what}\n".encode())


class Window:
    def __init__(self, line):
        head, self.title = line.split(" title=", 1)
        words = head.split()
        self.id = int(words[1])
        f = dict(w.split("=", 1) for w in words[2:])
        self.ws = int(f["ws"])
        self.x, self.y, self.w, self.h = map(int, f["rect"].split(","))
        self.drawn = tuple(map(int, f["drawn"].split(",")))
        # in pixels: all of it, and the app inside
        self.area, self.content = (tuple(map(int, f[k].split(","))) for k in ("area", "content"))
        self.flags = set(filter(None, f["flags"].split(",")))

    def __repr__(self):
        return f"<{self.id} ws{self.ws} {self.x},{self.y} {self.w}x{self.h} {self.drawn} {sorted(self.flags)} {self.title!r}>"

    @property
    def middle(self):
        return (self.x + self.w / 2) * 10, (self.y + self.h / 2) * 20


# where everything was when most tests were written; they click on fixed places
PLAIN = "start =\nrepeat_delay = 2000\nframe = retro\nbar_style = slim\nanimations = off\n"
if os.environ.get("NEW_LOOK"):  # today's look instead, for the tests that don't mind
    PLAIN = "start =\n"


class Nest:
    def __init__(self, config=PLAIN, env={}, beside=False, before=None, login=False):
        self.dir = Path(tempfile.mkdtemp(prefix="runewm-test-"))
        self.log = self.dir / "log"
        for name in ("home", "run", "bin", "home/.config/runewm"):
            (self.dir / name).mkdir(mode=0o700, parents=True, exist_ok=True)
        (self.dir / "home/.config/runewm/config").write_text(config)
        for stub in STUBS:
            path = self.dir / "bin" / stub
            path.write_text(f'#!/bin/sh\necho "{stub} $*" >> {self.dir}/stubs\n')
            path.chmod(0o755)
        # what apps need from the system, but none of the apps
        (self.dir / "share/applications").mkdir(parents=True)
        for path in Path("/usr/share").iterdir():
            if path.name != "applications":
                (self.dir / "share" / path.name).symlink_to(path)
        for name in ("Harmless One", "Harmless Two", "Harmless Three"):
            (self.dir / f"share/applications/{name.split()[1]}.desktop").write_text(
                f"[Desktop Entry]\nType=Application\nName={name}\nExec=/usr/bin/python3 {ROOT}/tests/client.py {name.split()[1]}\n")
        (self.dir / "bus.conf").write_text(
            f'<busconfig><type>session</type><listen>unix:path={self.dir}/run/bus</listen>'
            '<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow receive_sender="*" eavesdrop="true"/>'
            '<allow own="*"/></policy></busconfig>')
        # never the real one: three wrong passwords would lock the account of whoever runs the tests
        pam = self.dir / "pam"
        pam.write_text(PAM.replace("ASKED", f"{self.dir}/asked"))
        pam.chmod(0o755)
        kit = self.dir / "kit"
        kit.write_text(KIT.replace("ASKED", f"{self.dir}/kit-asked"))
        kit.chmod(0o755)
        self.env = {
            "RUNEWM_PAM": str(pam), "RUNEWM_POLKIT": str(kit),
            # nothing in here knows whether RuneWM is installed on this PC
            "RUNEWM_LOGIN_ROOT": f"{self.dir}/system",
            "PATH": f"{self.dir}/bin:/usr/bin:/bin", "HOME": f"{self.dir}/home", "XDG_RUNTIME_DIR": f"{self.dir}/run",
            "DBUS_SESSION_BUS_ADDRESS": f"unix:path={self.dir}/run/bus", "LANG": "C.UTF-8", "USER": "test", "SHELL": "/bin/sh",
            "XDG_DATA_DIRS": f"{self.dir}/share",
            "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=/nonexistent/system-bus",
            "XCURSOR_PATH": "/usr/share/icons", "GTK_A11Y": "none", "NO_AT_BRIDGE": "1",
            "RUST_BACKTRACE": "1", "NO_COLOR": "1",
            # Mesa without a card, for the whole session: RUNEWM_SOFTWARE=1 tests/run.py
            **{k: v for k, v in os.environ.items() if k == "RUNEWM_SOFTWARE"}, **env,
        }
        # rows the bar takes
        self.top = 1 if "slim" in config else 2
        self.may_end = False  # it ends by itself in this test
        self.expected = []  # parts of error lines that are fine in this test
        self.kids, self.apps = [], {}
        self.spawn(["dbus-daemon", f"--config-file={self.dir}/bus.conf", "--nofork"])
        if before:
            self.until((self.dir / "run/bus").exists, "the bus")
            before(self)
        ours = theirs = None
        if login:
            # the test plays the service behind the login screen
            ours, theirs = socket.socketpair()
            self.service = Service(ours)
        self.wm = self.spawn([str(BINARY), "--headless", *(["--beside"] if beside else ["--login"] if login else [])], stdin=theirs)
        if theirs:
            theirs.close()
        self.until(lambda: list((self.dir / "run").glob("runewm-*.sock")), "the WM to start", 20)
        self.env["WAYLAND_DISPLAY"] = next((self.dir / "run").glob("runewm-*.sock")).stem.removeprefix("runewm-")

    def __enter__(self):
        return self

    def __exit__(self, kind, *_):
        alive = self.wm.poll() is None
        ran = len(self.log.read_text(errors="replace"))
        for kid in reversed(self.kids):
            if kid.poll() is None:
                os.killpg(kid.pid, signal.SIGTERM)
        end = time.time() + 3
        for kid in self.kids:
            try:
                kid.wait(max(0, end - time.time()))
            except subprocess.TimeoutExpired:
                os.killpg(kid.pid, signal.SIGKILL)
        text = self.log.read_text(errors="replace")
        # Xwayland closing at the end is how it should be
        text = text[:ran] + "\n".join(l for l in text[ran:].splitlines() if "x11rb: Event thread" not in l and "Xwayland terminated" not in l)
        bad = [l for l in text.splitlines() if ("runewm" in l or "smithay" in l) and ("ERROR" in l or "panicked" in l)
               and not any(e in l for e in self.expected)]
        for line in sorted({l.split("Z", 1)[-1] for l in text.splitlines() if " WARN " in l and "Z" in l and "become drm master" not in l}):
            print("note:", line[:300])
        if kind or not (alive or self.may_end) or bad:
            print(f"---- log: {self.log}\n" + "\n".join(text.splitlines()[-40:]))
            assert kind or alive or self.may_end, "the WM died"
            assert kind or not bad, bad
        else:
            left = [p.name for p in (self.dir / "run").iterdir() if p.name.startswith(("wayland-", "runewm-"))]
            assert self.wm.returncode or not left, f"left behind: {left}"
            # a stub that was called at the very end may still write its line in there
            shutil.rmtree(self.dir, ignore_errors=True)

    def spawn(self, command, stdin=None, **env):
        with open(self.log, "ab") as log:
            kid = subprocess.Popen([*LEASH, *command], env=self.env | env, stdin=stdin or subprocess.DEVNULL, stdout=log, stderr=log,
                                   start_new_session=True, cwd=self.dir / "home")
        self.kids.append(kid)
        return kid

    def msg(self, *words, check=True):
        out = subprocess.run([str(BINARY), "msg", *map(str, words)], env=self.env, capture_output=True, text=True, timeout=10)
        assert out.returncode == 0 or not check, f"msg {words}: {out.stderr}"
        return out.stdout if check else out.stderr

    def at_once(self, *lines):
        """several messages within one frame, faster than programs can start"""
        for line in lines:
            with socket.socket(socket.AF_UNIX) as s:
                s.connect(f"{self.env['XDG_RUNTIME_DIR']}/runewm-{self.env['WAYLAND_DISPLAY']}.sock")
                s.sendall(line.encode() + b"\n")
                answer = s.makefile().read()
            assert not answer.startswith("error"), (line, answer)

    def until(self, check, what, seconds=8):
        end = time.time() + seconds
        while time.time() < end:
            if result := check():
                return result
            assert not self.kids or self.kids[-1] is not getattr(self, "wm", None) or self.wm.poll() is None, "the WM died"
            time.sleep(0.03)
        raise AssertionError(f"waited too long for {what}\n{self.msg('state') if 'WAYLAND_DISPLAY' in self.env else ''}")

    # ---- looking
    def state(self):
        text = self.msg("state")
        s = {l.split()[0]: l.split()[1:] for l in text.splitlines() if not l.startswith("window ")}
        self.ws, self.focus = int(s["workspace"][0]), int(s["focus"][0])
        self.pointer = tuple(map(float, s["pointer"]))
        self.raw = s
        return [Window(l) for l in text.splitlines() if l.startswith("window ")]

    def win(self, title):
        return next((w for w in self.state() if re.search(title, w.title)), None)

    def wait_win(self, title, check=lambda w: True, seconds=10):
        def look():
            w = self.win(title)
            return w if w and check(w) else None
        return self.until(look, f"window {title!r}", seconds)

    def bar(self, part):
        """the middle of a part of the bar"""
        self.state()
        x, y, w, h = map(int, self.raw[f"bar-{part}"])
        return x + w / 2, y + h / 2

    def window(self, title):
        return next(w for w in self.state() if w.title == title)

    def raw_line(self, start):
        """the words of the first line of the state that begins like this"""
        return next(l.split() for l in self.msg("state").splitlines() if l.startswith(start + " "))

    def menu(self):
        """the open menu: the search or the title first, then its lines, each with its place on screen"""
        rows = [l.split(" ", 3)[1:] for l in self.msg("state").splitlines() if l.startswith("menu-row")]
        return [(int(x), int(y), text) for x, y, text in rows]

    def still(self, seconds=8):
        """waits until nothing moves"""
        self.until(lambda: "moving false" in self.msg("state"), "everything to stand still", seconds)

    def shot(self, png):
        ppm = self.dir / "shot.ppm"
        self.msg("screenshot", ppm)
        subprocess.run(["magick", ppm, png], check=True)

    def pixels(self, x, y, w, h):
        ppm = self.dir / "pixel.ppm"
        self.msg("screenshot", ppm)
        head, body = ppm.read_bytes().split(b"\n", 1)
        width = int(head.split()[1])
        at = lambda x, y: tuple(body[(y * width + x) * 3:(y * width + x) * 3 + 3])
        return [at(int(x) + i, int(y) + j) for j in range(h) for i in range(w)]

    def pixel(self, x, y):
        return self.pixels(x, y, 1, 1)[0]

    # ---- doing
    def kitty(self, title, *command):
        # there can be one with that title already
        had = {w.id for w in self.state()}
        self.spawn(["/usr/bin/kitty", "--config", "NONE", "-o", "background=#203040", "-o", "remember_window_size=no", "-T", title,
                    *(command or ("sh",))])
        return self.until(lambda: next((w for w in self.state() if w.id not in had and re.search(title, w.title)), None), f"window {title!r}")

    def app(self, title, *flags, wait=True, **env):
        """tests/client.py; what it prints ends up in `heard`"""
        kid = self.spawn(["/usr/bin/python3", str(ROOT / "tests/client.py"), title, *flags], **env)
        self.apps[title] = kid
        return self.wait_win(f"^{re.escape(title)}$") if wait else kid

    def heard(self, title):
        text = self.log.read_text(errors="replace")
        return [l[len(title) + 1:] for l in text.splitlines() if l.startswith(title + " ")]

    def hears(self, title, what, since=0):
        """waits until the app prints exactly this line"""
        return self.until(lambda: what in self.heard(title)[since:], f"{title!r} to hear {what!r}", 5)

    def settle(self):
        """waits until every visible window drew the size it was given, then checks the layout makes sense"""
        def fits():
            wins = [w for w in self.state() if "visible" in w.flags]
            for w in wins:
                if w.drawn != w.content[2:] and "floating" not in w.flags:
                    return False
            return wins or True
        wins = self.until(fits, "windows to draw their size", 5)
        wins = [] if wins is True else wins
        tiles = [w for w in wins if not w.flags & {"floating", "maximized", "fullscreen"}]
        for i, a in enumerate(tiles):
            assert a.x >= 0 and a.y >= self.top and a.x + a.w <= 192 and a.y + a.h <= 54, f"off screen: {a}"
            for b in tiles[:i]:
                assert a.x + a.w <= b.x or b.x + b.w <= a.x or a.y + a.h <= b.y or b.y + b.h <= a.y, f"{a} over {b}"
        if tiles and not any(w.flags & {"maximized", "fullscreen"} for w in wins):
            assert sum(w.w * w.h for w in tiles) == 192 * (54 - self.top), f"holes: {tiles}"
        assert (self.focus != 0) == bool(wins), f"focus {self.focus} with {wins}"
        assert not wins or self.focus in [w.id for w in wins], f"focus {self.focus} is not in {wins}"
        self.still()
        return wins

    def keys(self, *names):
        for name in names:
            self.msg("key", KEYS[name], 1)
        for name in reversed(names):
            self.msg("key", KEYS[name], 0)

    def go(self, x, y):
        self.msg("motion", x, y)

    def use_x11(self):
        """Apps started from now on can only find the X server."""
        display = self.until(lambda: re.search(r"^x11 (:\d+)$", self.msg("state"), re.M), "Xwayland")[1]
        self.env |= dict(DISPLAY=display, GDK_BACKEND="x11", SDL_VIDEODRIVER="x11", QT_QPA_PLATFORM="xcb")

    def click(self, x, y, button=LEFT):
        self.go(x, y)
        self.msg("button", button, 1)
        self.msg("button", button, 0)

    def drag(self, start, end, button=LEFT, pause=0):
        self.go(*start)
        self.msg("button", button, 1)
        for i in range(1, 6):
            self.go(*(a + (b - a) * i / 5 for a, b in zip(start, end)))
            time.sleep(pause)
        self.msg("button", button, 0)


def fakes(*which):
    """for `before`: plays the services behind the bar, on the bus of the test for both of the usual ones"""
    def start(n):
        n.env["DBUS_SYSTEM_BUS_ADDRESS"] = n.env["DBUS_SESSION_BUS_ADDRESS"]
        n.fakes = n.dir / "fakes"
        n.spawn(["/usr/bin/python3", str(ROOT / "tests/fakes.py"), str(n.fakes), *which])
        n.until(n.fakes.exists, "the fakes")
        n.asked = lambda: n.fakes.read_text().splitlines()
    return start
