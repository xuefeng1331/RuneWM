"""The login screen. The service behind it is played by the test, and the accounts are in a folder of its own."""
import time

from nest import fakes
from t_gate import gate, screen, spot, stubs, write

LOOK = "wallpaper = plain\nsignature =\nsnow = off\nanimations = off\nrepeat_delay = 2000\n"


def computer(*more, look=LOOK, people=("ann:x:1000:1000::", "tess:x:1001:1001:Tess Ter"), desktops=("hyprland=Hyprland", "runewm=RuneWM")):
    """a small one, in a folder"""
    def make(n):
        root = n.dir / "pc"
        for place in ("etc/runewm", "usr/share/wayland-sessions", "var/lib/runewm-login"):
            (root / place).mkdir(parents=True)
        (root / "etc/passwd").write_text("root:x:0:0::/root:/bin/bash\n" + "".join(f"{p}:/home/x:/bin/bash\n" for p in people))
        (root / "etc/runewm/login.conf").write_text(look)
        for desktop in desktops:
            name, says = desktop.split("=")
            (root / f"usr/share/wayland-sessions/{name}.desktop").write_text(f"[Desktop Entry]\nName={says}\nExec=start-{name}\n")
        (root / "var/lib/runewm-login/last").write_text("user tess\ndesktop tess hyprland\n")
        (root / "var/lib/runewm-login/screen").write_text("resolution = 1920x1080\nrefresh = 60.00\n")
        n.env["RUNEWM_LOGIN_ROOT"] = str(root)
        for do in more:
            do(n)
    return dict(login=True, before=make)


def comes(n):
    """who, to which desktop, and the power mode"""
    return tuple(next(l for l in n.msg("state").splitlines() if l.startswith("comes ")).split(" ")[1:])


def press(n, name):
    """as soon as it is there"""
    n.until(lambda: f"gate-{name} " in n.msg("state"), name)
    n.click(*spot(n, name))


def test_come_in(n):
    s = n.service
    number, who = s.hear("login")
    assert who == "tess", "whoever came last comes first"
    s.say(number, "ask secret Password: ")
    n.until(lambda: comes(n)[:2] == ("tess", "hyprland"), "what Tess used last")
    n.still()
    before = screen(n)
    write(n, "runes")
    n.until(lambda: gate(n)[1] == 5, "five runes")
    assert s.quiet(), "nobody is asked before Enter"
    n.keys("enter")
    assert s.hear("answer") == (number, "runes")
    assert gate(n)[0] == "checking"
    s.say(number, "ok")
    assert s.hear("start") == (number, "hyprland"), "the session gets ready right away"
    assert s.hear("go") == (number, "")
    assert gate(n)[0] == "open"
    n.still()
    # nothing but the wallpaper is left for the desktop to begin with
    assert len(set(n.pixels(0, 0, 1920, 1080))) == 1, "something is left on the wallpaper"
    assert before != screen(n)
    # it stays exactly like this until the service says goodbye
    write(n, "abc")
    n.keys("enter")
    assert s.quiet() and gate(n)[0] == "open"
    n.may_end = True
    s.line.close()
    n.until(lambda: n.wm.poll() is not None, "it to end")
    assert n.wm.returncode == 0


def test_wrong_and_again(n):
    s = n.service
    first, _ = s.hear("login")
    s.say(first, "ask secret Password: ")
    write(n, "wrong")
    n.keys("enter")
    assert s.hear("answer") == (first, "wrong")
    s.say(first, "no Authentication failure")
    n.until(lambda: gate(n)[0] == "wrong", "a no")
    second, who = s.hear("login")
    assert (second > first, who) == (True, "tess")
    # an answer that belongs to the try before opens nothing
    s.say(first, "ok")
    s.say(second, "ask secret Password: ")
    assert s.quiet() and gate(n)[0] != "open"
    # a second question
    write(n, "code")
    n.keys("enter")
    assert s.hear("answer") == (second, "code")
    s.say(second, "ask plain Code from your phone: ")
    n.until(lambda: gate(n)[:2] == ("waiting", 0), "the question")
    write(n, "42")
    n.keys("enter")
    assert s.hear("answer") == (second, "42")
    s.say(second, "ok")
    assert s.hear("start")[0] == second and s.hear("go")[0] == second


def test_another_person_and_desktop(n):
    s = n.service
    first, _ = s.hear("login")
    s.say(first, "ask secret Password: ")
    write(n, "tess")
    press(n, "person1")
    second, who = s.hear("login")
    assert who == "ann" and second != first, "every person has a try of their own"
    assert comes(n)[:2] == ("ann", "runewm"), "for somebody new it is RuneWM"
    assert gate(n)[1] == 0, "what was typed for somebody else is gone"
    s.say(second, "ask secret Password: ")
    press(n, "desktop")
    press(n, "line0")
    n.until(lambda: comes(n)[1] == "hyprland", "the other desktop")
    press(n, "person-1")
    third, who = s.hear("login")
    assert who == "tess" and comes(n)[1] == "hyprland"
    s.say(third, "ask secret Password: ")
    press(n, "desktop")
    n.keys("down")
    n.keys("enter")
    write(n, "runes")
    n.keys("enter")
    assert s.hear("answer") == (third, "runes")
    s.say(third, "ok")
    assert s.hear("start") == (third, "runewm")


def test_the_desktop_did_not_start(n):
    s = n.service
    number, _ = s.hear("login")
    s.say(number, "ok")  # PAM may ask nothing at all
    s.hear("start"), s.hear("go")
    s.say(number, "back The desktop closed right away. Try again, or choose another one")
    n.until(lambda: "closed right away" in gate(n)[2], "the reason")
    again, who = s.hear("login")
    assert again > number and who == "tess" and gate(n)[0] == "waiting"
    s.say(again, "ask secret Password: ")
    write(n, "runes")
    n.keys("enter")
    assert s.hear("answer") == (again, "runes")


def test_nothing_else_works(n):
    """whoever sits in front of it can only log in, or turn the computer off"""
    s = n.service
    number, _ = s.hear("login")
    s.say(number, "ask secret Password: ")
    n.still()
    for keys in (("super", "enter"), ("super", "q"), ("super", "r"), ("super", "comma"), ("super", "l"), ("super", "e"), ("super", "shift", "e"), ("super", "v"),
                 ("ctrl", "alt", "backspace"), ("ctrl", "alt", "delete"), ("alt", "tab"), ("sysrq",), ("super",)):
        n.keys(*keys)
    n.click(5, 5)
    n.click(960, 700, 273)
    n.keys("esc")
    assert "win " not in n.msg("state") and gate(n)[0] == "waiting" and n.wm.poll() is None
    assert not (n.dir / "stubs").exists(), (n.dir / "stubs").read_text()
    assert not any(p.name.startswith("X") for p in n.dir.glob("run/*")), "no X server is needed here"
    log = n.log.read_text()
    assert "Xwayland" not in log and "X11 apps on" not in log
    assert s.quiet(), "none of that is anybody's business"


def test_nonsense(n):
    """the service never does this, but a crash here would leave a computer without a login"""
    s = n.service
    number, _ = s.hear("login")
    for line in ("", " ", "x", "-1 ok", f"{number}", f"{number} ", f"{number} okay", "99999999999 ok", f"{number + 1} ok", f"{number} ask", "ok", "\x00\x01"):
        s.line.sendall(line.encode() + b"\n")
    s.line.sendall(b"\xff\xfe\n" + f"{number} tell ".encode() + b"x" * 5000 + b"\n")
    s.say(number, "ask secret Password: ")
    n.until(lambda: gate(n)[0] == "waiting", "it to live")
    write(n, "runes")
    n.keys("enter")
    assert s.hear("answer") == (number, "runes")


def test_nobody_listed(n):
    """accounts from elsewhere: PAM asks for the name"""
    s = n.service
    number, who = s.hear("login")
    assert who == ""
    s.say(number, "ask plain login: ")
    write(n, "eve")
    n.keys("enter")
    assert s.hear("answer") == (number, "eve")
    s.say(number, "ask secret Password: ")
    write(n, "runes")
    n.keys("enter")
    assert s.hear("answer") == (number, "runes")


def test_login_power(n):
    s = n.service
    number, _ = s.hear("login")
    s.say(number, "ask secret Password: ")
    n.until(lambda: comes(n)[2] == "balanced", "the power mode")
    press(n, "mode")
    press(n, "line2")
    n.until(lambda: any("performance" in l for l in n.asked()), "the service to hear it")
    n.until(lambda: comes(n)[2] == "performance", "the new one")
    # turning it off needs a second click. The first one counts even where a list was a moment ago
    where = "motion {} {}".format(*spot(n, "shut-down"))
    press(n, "mode")
    n.until(lambda: "gate-line2 " in n.msg("state"), "the list")
    press_it = ["button 272 1", "button 272 0"]
    n.at_once("motion {} {}".format(*spot(n, "line2")), *press_it, where, *press_it)
    assert not stubs(n, "systemctl poweroff")
    press(n, "shut-down")
    n.until(lambda: stubs(n, "systemctl poweroff"), "it to turn off")


def test_moves(n):
    """with everything on: it comes, it goes, and the monitor is only handed over when it is gone"""
    s = n.service
    number, _ = s.hear("login")
    n.until(lambda: n.raw_line("moving")[1] == "true", "it to come")
    s.say(number, "ask secret Password: ")
    write(n, "runes")
    n.keys("enter")
    s.hear("answer")
    s.say(number, "ok")
    s.hear("start")
    began = time.time()
    s.hear("go")
    assert 1 < time.time() - began < 3, time.time() - began
    s.say(number, "back Not today")
    n.until(lambda: "Not today" in gate(n)[2], "the reason")
    s.hear("login")


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.nest = computer()
test_nobody_listed.nest = computer(people=())
test_login_power.nest = computer(fakes("power"))
test_moves.nest = computer(look="lock_time = 1500\nauto_login = nobody\n")
