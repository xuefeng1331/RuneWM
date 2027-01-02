"""install.sh, with somebody at the keyboard. pacman, sudo, curl and the rest are played, so nothing is ever installed."""
import codecs
import fcntl
import hashlib
import os
import pty
import re
import select
import struct
import subprocess
import termios
import time

from nest import ROOT

PACMAN = r'''#!/bin/bash
echo "pacman $*" >> "$PLAY/calls"
case $1 in
	-T) shift; for p; do grep -qx "$p" "$PLAY/installed" || { echo "$p"; bad=1; }; done; [ -z "$bad" ] || exit 127 ;;
	-Q) shift; for p; do grep -qx "$p" "$PLAY/installed" && echo "$p 1.0-1"; done; true ;;
	-Syu) rm -f "$PLAY/old" ;;
	-S | -U) [ ! -e "$PLAY/old" ] || { echo "error: failed retrieving file 'x' from y : 404"; exit 1; }; [ ! -e "$PLAY/breaks" ] || { echo "error: it broke"; exit 1; } ;;
esac
'''
CURL = r'''#!/bin/bash
echo "curl $*" >> "$PLAY/calls"
case "$*" in
	*releases/latest) [ -e "$PLAY/offline" ] && exit 6; printf 'https://github.com/xuefeng1331/RuneWM/releases/tag/v1.2.3' ;;
	*) while [ $# != 0 ]; do [ "$1" = -o ] && { case $2 in *.sha256) cat "$PLAY/sum" > "$2" ;; *) echo package > "$2" ;; esac; shift; }; shift; done ;;
esac
'''
SAYS = '#!/bin/bash\necho "$(basename "$0") $*" >> "$PLAY/calls"\n'
NAME = "runewm-1.2.3-1-x86_64.pkg.tar.zst"


class Person:
    """a terminal, and somebody who types"""

    def __init__(self, n, *args, size=(30, 100), installed="kitty chromium dolphin noto-fonts-cjk", term="xterm-256color", tty=True):
        self.n, self.dir, self.seen = n, n.dir / "play", ""
        # a rune is three bytes, and they may come in two pieces
        self.decode = codecs.getincrementaldecoder("utf-8")("replace").decode
        bin = self.dir / "bin"
        bin.mkdir(parents=True, exist_ok=True)
        (self.dir / "home").mkdir(exist_ok=True)
        (self.dir / "installed").write_text("\n".join(installed.split()) + "\n")
        if not (self.dir / "sum").exists():
            (self.dir / "sum").write_text(hashlib.sha256(b"package\n").hexdigest() + f"  {NAME}\n")
        (self.dir / "calls").write_text("")
        for name, text in dict(pacman=PACMAN, curl=CURL, sudo=SAYS + '[ "$1" = -v ] || [ "$1" = -n ] || "$@"\n', systemctl=SAYS, runewm=SAYS + "echo runewm 1.2.3\n", **{"runewm-login": SAYS}).items():
            (bin / name).write_text(text)
            (bin / name).chmod(0o755)
        env = dict(PATH=f"{bin}:/usr/bin", HOME=str(self.dir / "home"), TERM=term, LANG="C.UTF-8", COLORTERM="truecolor", PLAY=str(self.dir))
        self.master, theirs = pty.openpty()
        self.resize(*size)
        # the way `curl | bash` does it: the script comes in where the keyboard would be
        text = (ROOT / "install.sh").read_text()
        # what is installed on this PC is none of its business
        for real in "/usr/bin/runewm", "/etc/systemd/system/display-manager.service":
            assert real in text, real
            text = text.replace(real, f"{self.dir}/system{real}")
        (self.dir / "install.sh").write_text(text)
        with open(self.dir / "install.sh") as script:
            self.it = subprocess.Popen(["bash", "-s", "--", *args], stdin=script, stdout=theirs, stderr=theirs, env=env, cwd=self.dir, start_new_session=True,
                                       preexec_fn=(lambda: fcntl.ioctl(1, termios.TIOCSCTTY, 0)) if tty else None)
        os.close(theirs)

    def resize(self, rows, cols):
        fcntl.ioctl(self.master, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    def read(self, wait=0.05):
        while select.select([self.master], [], [], wait)[0]:
            try:
                self.seen += self.decode(os.read(self.master, 65536))
            except OSError:
                return
        return

    def page(self):
        """the last whole page, without colors"""
        return re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", self.seen.split("\x1b[H")[-1])

    def sees(self, what, seconds=8):
        end = time.time() + seconds
        while time.time() < end:
            self.read()
            if what in self.page():
                return self.page()
        raise AssertionError(f"{what!r} isn't there:\n{self.page()}")

    def type(self, *keys):
        for key in keys:
            self.read()
            os.write(self.master, dict(enter=b"\n", up=b"\x1b[A", down=b"\x1b[B", left=b"\x1b[D", esc=b"\x1b").get(key, key.encode()))
            time.sleep(0.12)

    def ends(self, seconds=15):
        end = time.time() + seconds
        while time.time() < end and self.it.poll() is None:
            self.read()
        self.read()
        assert self.it.poll() is not None, self.page()
        return self.it.returncode

    def did(self):
        """what really was changed"""
        return [l for l in (self.dir / "calls").read_text().splitlines() if re.match(r"pacman -[SU]|runewm-login|systemctl", l)]


def test_the_usual_way(n):
    p = Person(n)
    page = p.sees("Nothing happens before")
    assert "RuneWM 1.2.3" in page
    assert len({len(l) for l in page.splitlines() if l.strip()}) == 1, "the frame is straight:\n" + page
    p.type("enter")
    page = p.sees("Enter go on   Left back")
    assert "A terminal: kitty  (you have it)" in page and "Sound" in page
    # without screenshots, with typing
    p.type("down", "down", " ", "up", "up", "up", " ", "enter")
    page = p.sees("How do you want to log in?")
    p.type("down", "enter")
    page = p.sees("Go back")
    assert "instead of" in page and "fcitx5-unikey" in page and "grim" not in page and "kitty" not in page, page
    assert not p.did(), "nothing before they agree"
    # back and forth: what was chosen stays
    p.type("left")
    p.sees("How do you want to log in?")
    p.type("enter")
    assert "instead of" in p.sees("Go back")
    p.type("enter")
    p.sees("RuneWM is here", 20)
    did = p.did()
    assert [d.split()[:2] for d in did] == [["pacman", "-S"], ["pacman", "-U"], ["runewm-login", "use"]], did
    assert "wireplumber" in did[0] and "grim" not in did[0] and "--needed --noconfirm" in did[0]
    assert NAME in did[1]
    p.type("enter")
    assert p.ends() == 0
    assert "\x1b[?25h" in p.seen and p.seen.rfind("\x1b[?1049l") > p.seen.rfind("\x1b[?1049h"), "the terminal is as it was"
    assert "systemctl reboot" not in p.did(), "later is the usual answer"
    assert not list(p.dir.glob("tmp*"))


def test_stop_and_small(n):
    for keys in (["q"], ["enter", "esc"], ["enter", "enter", "enter", "q"], ["enter", "enter", "enter", "down", "enter", "q"]):
        p = Person(n)
        p.sees("Nothing happens before")
        p.type(*keys)
        assert p.ends() == 130, keys
        assert "Nothing was changed" in p.seen and not p.did(), keys
    p = Person(n, size=(15, 60))
    p.sees("a bit bigger")
    p.resize(30, 90)
    p.sees("Nothing happens before")
    # the plain console has no runes
    p.type("q"), p.ends()
    p = Person(n, term="linux", size=(25, 80))
    page = p.sees("Nothing happens before")
    assert page.isascii(), page
    p.type("q"), p.ends()


def test_restart(n):
    p = Person(n, installed="wireplumber")
    p.sees("Nothing happens before")
    p.type("enter", "enter", "enter")
    p.sees("Go back")
    p.type("enter")
    p.sees("RuneWM is here", 20)
    p.type("left", "enter")
    assert p.ends() == 0
    assert p.did()[-1] == "systemctl reboot" and not any("runewm-login" in d for d in p.did()), p.did()


def test_trouble(n):
    play = n.dir / "play"
    play.mkdir()
    # lists that are too old: everything is updated, and it goes on
    (play / "old").touch()
    p = Person(n, "--yes", tty=False)
    assert p.ends() == 0, p.seen
    assert [d.split()[1] for d in p.did()] == ["-S", "-Syu", "-S", "-U"], p.did()
    assert "the usual parts" not in p.seen and "Done." in p.seen
    # nobody to ask
    assert Person(n, tty=False).ends() == 1
    for name, words in (("breaks", "couldn't be installed"), ("offline", "Check your connection")):
        (play / name).touch()
        p = Person(n, "--yes", tty=False)
        assert p.ends() == 1 and words in p.seen, p.seen
        (play / name).unlink()
    # a download that isn't what it should be
    (play / "sum").write_text("0" * 64 + f"  {NAME}\n")
    p = Person(n, "--yes", tty=False)
    assert p.ends() == 1 and "damaged" in p.seen and not p.did(), p.seen
    assert Person(n, "--what").ends() == 2


# it refuses to go on without systemd
for test in test_the_usual_way, test_stop_and_small, test_restart:
    test.needs = ["/run/systemd/system"]
