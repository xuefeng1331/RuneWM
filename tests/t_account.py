"""The account page of the settings. What needs an administrator is tested on the virtual PC, see vm/logins.py."""
import subprocess

from nest import fakes
from t_gate import gate
from t_settings import mark, press, rows, value


def account(n):
    n.keys("super", "comma"), n.still()
    press(n, "page Account"), n.still()


def test_name_and_picture(n):
    account(n)
    n.until(lambda: value(n, "Your name") == "Tess Ter", "the name from the service")
    assert not any("login" in r or "Log in" in r for r in rows(n)), "there is no login screen of ours here"
    mark(n, "Your name")
    n.keys("enter"), n.keys("ctrl", "a"), [n.keys(c) for c in "ann"], n.keys("enter")
    n.until(lambda: "name ann" in n.asked(), "the service to hear it")
    n.until(lambda: value(n, "Your name") == "ann", "the new name")
    # a picture of any size and kind becomes a small square one
    subprocess.run(["magick", "-size", "900x300", "gradient:red-blue", n.dir / "home/w.webp"], check=True)
    mark(n, "Your picture")
    n.keys("enter"), n.keys("ctrl", "a"), [n.keys(*k) for k in (["shift", "grave"], ["slash"], ["w"], ["dot"], ["w"], ["e"], ["b"], ["p"])], n.keys("enter")
    n.until(lambda: any(l.startswith("picture /") for l in n.asked()), "the picture")
    file = next(l for l in n.asked() if l.startswith("picture /")).split(" ", 1)[1]
    assert subprocess.run(["magick", "identify", "-format", "%m %wx%h", file], capture_output=True, text=True).stdout == "PNG 384x384"


def test_nickname(n):
    account(n)
    mark(n, "Nickname")
    n.keys("enter"), [n.keys(c) for c in "storm"], n.keys("enter"), n.still()
    assert "nickname = storm" in (n.dir / "home/.config/runewm/config").read_text()
    n.keys("esc"), n.keys("super", "l")
    n.until(lambda: gate(n), "the lock")
    n.shot("/tmp/runewm-nickname.png")


test_name_and_picture.nest = dict(config="start =\nanimations = off\nsnow = off\nrepeat_delay = 2000\n", before=fakes("accounts"))
test_nickname.nest = dict(config="start =\nanimations = off\nsnow = off\nrepeat_delay = 2000\n")
