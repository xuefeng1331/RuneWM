"""The login manager, on a virtual PC with a real systemd. Tess and Ann have accounts there, and the password is "runes"."""
import time


def until(what, check, seconds=10):
    end = time.time() + seconds
    while not (got := check()):
        assert time.time() < end, f"waited {seconds} s for {what}"
        time.sleep(.05)
    return got


def front(v):
    return v.run("cat /sys/class/tty/tty0/active").strip()


def talk(v, who, *words):
    """asks the RuneWM of this account"""
    return v.run(f"D=/run/user/$(id -u {who}); env XDG_RUNTIME_DIR=$D WAYLAND_DISPLAY=$(ls $D 2>/dev/null | grep -m1 -x 'wayland-[0-9]') runewm msg {' '.join(words)} 2>/dev/null")


def gate(v):
    """the state of the login screen, how many letters there are, and what it says"""
    line = next((l for l in talk(v, "runewm-login", "state").splitlines() if l.startswith("gate ")), "")
    return line.split(" ", 3)[1:] if line else None


def comes(v):
    return next((l.split(" ")[1:] for l in talk(v, "runewm-login", "state").splitlines() if l.startswith("comes ")), None)


def login_screen(v, seconds=15):
    until("the login screen", lambda: front(v) == "tty1" and (gate(v) or [""])[0] == "waiting", seconds)
    time.sleep(.2)


def inside(v, who, seconds=15):
    until(f"the desktop of {who}", lambda: "screen" in talk(v, who, "state") and front(v) != "tty1", seconds)
    # the login screen has done its job
    until("the login screen to end", lambda: not v.run("pgrep -u runewm-login -x runewm"), 20)


def bright(v):
    v.qmp("screendump", filename=str(v.d / "s.ppm"))
    dots = (v.d / "s.ppm").read_bytes().split(b"\n", 3)[3][::97]
    return sum(dots) / max(1, len(dots))


def corner(v):
    """a place where there is only wallpaper"""
    v.qmp("screendump", filename=str(v.d / "s.ppm"))
    _, size, _, body = (v.d / "s.ppm").read_bytes().split(b"\n", 3)
    return tuple(body[(int(size.split()[0]) * 700 + 60) * 3:][:3])


def film(v, seconds):
    """how dark it gets meanwhile"""
    end, least = time.time() + seconds, 255
    while time.time() < end:
        least = min(least, bright(v))
    return least


def said(v):
    return v.run("journalctl -b -u runewm-login -o cat --no-pager")


def click(v, name):
    x, y, w, h = next(map(int, l.split()[1:]) for l in talk(v, "runewm-login", "state").splitlines() if l.startswith(name + " "))
    v.qmp("input-send-event", events=[dict(type="abs", data=dict(axis=a, value=int(p * 32767 / s))) for a, p, s in (("x", x + w / 2, 1280), ("y", y + h / 2, 800))])
    time.sleep(.2), v.button(True), v.button(False)


def fine(v):
    """nothing else on this PC has suffered"""
    assert not v.run("systemctl --failed --no-legend"), v.run("systemctl --failed --no-legend; journalctl -b -p err --no-pager | tail")


def test_login_and_logout(v):
    login_screen(v)
    assert comes(v)[:2] == ["tess", "runewm"], comes(v)
    # it can do nothing, and nobody can see a password in the list of programs
    who = v.run("ps -o user:20= -C runewm").split()
    assert who == ["runewm-login"], who
    v.type("wrong\n")
    until("no", lambda: gate(v)[0] == "wrong")
    v.type("runes")
    until("five runes", lambda: gate(v)[1] == "5")
    assert "runes" not in v.run("ps -eo args | grep -v grep | grep -i runes")
    v.key("ret")
    assert film(v, 3) > 5, "it was black for a moment"
    inside(v, "tess")
    env = dict(l.split("=", 1) for l in v.run("tr '\\0' '\\n' < /proc/$(pgrep -u tess -x runewm)/environ").splitlines() if "=" in l)
    want = dict(USER="tess", LOGNAME="tess", HOME="/home/tess", SHELL="/bin/bash", XDG_SEAT="seat0", XDG_SESSION_TYPE="wayland", XDG_SESSION_CLASS="user",
                XDG_CURRENT_DESKTOP="RuneWM", XDG_SESSION_DESKTOP="runewm", XDG_RUNTIME_DIR="/run/user/1000", XDG_VTNR=front(v)[3:], RUNEWM_LOGIN="1")
    assert want.items() <= env.items() and env["LANG"], {k: env.get(k) for k in want}
    ids = v.run("grep -E '^(Uid|Gid|Groups)' /proc/$(pgrep -u tess -x runewm)/status").split()
    assert ids == ["Uid:", *["1000"] * 4, "Gid:", *["1000"] * 4, "Groups:", "1000"], ids
    assert v.run("grep -c . /proc/$(pgrep -f 'session 1')/environ") == "0" or v.run("setpriv --reuid 1000 --clear-groups cat /proc/$(pgrep -f 'session 1')/maps | head -1").count("denied"), "nobody looks into it"
    # nothing of ours came along: no socket of the service, no file of root
    opened = v.run("ls -l /proc/$(pgrep -u tess -x runewm)/fd")
    assert "shadow" not in opened and "/dev/tty1\n" not in opened, opened
    assert v.run("cat /proc/$(pgrep -u tess -x runewm)/cmdline | tr '\\0' ' '").split() == ["runewm"]
    assert "tess" in v.run("loginctl list-sessions --no-legend | grep ' user '")
    time.sleep(5)
    assert v.run("cat /var/lib/runewm-login/screen").splitlines()[0] == "resolution = 1280x800"
    v.key("ctrl", "alt", "backspace")
    assert film(v, 3) > 5, "it was black for a moment on the way back"
    login_screen(v)
    assert v.run("cat /var/lib/runewm-login/last").splitlines() == ["user tess", "desktop tess runewm"]
    # and once more
    v.type("runes\n")
    inside(v, "tess")
    fine(v)


def test_broken_desktop(v):
    """a desktop that ends right away: the login screen stays and says so"""
    login_screen(v)
    v.key("tab")
    v.key("ret"), time.sleep(.3)
    v.key("up"), v.key("ret")
    until("the broken one", lambda: comes(v)[1] == "broken")
    v.type("runes\n")
    assert film(v, 2.5) > 5, "it was black for a moment"
    until("the reason", lambda: gate(v) and len(gate(v)) > 2 and "closed right away" in gate(v)[2], 15)
    login_screen(v)
    # the other one still works
    v.key("tab"), v.key("ret"), time.sleep(.3), v.key("down"), v.key("ret")
    until("RuneWM", lambda: comes(v)[1] == "runewm")
    v.type("runes\n")
    inside(v, "tess")
    fine(v)


def test_the_picture_stays(v):
    """the login screen and the desktop have the same picture, and nothing else is to be seen in between"""
    login_screen(v)
    v.run("magick -size 64x36 xc:#ff2020 /home/tess/red.png; mkdir -p /home/tess/.config/runewm; "
          "printf 'wallpaper = ~/red.png\\nwallpaper_as = picture\\nsnow = off\\nstart =\\n' > /home/tess/.config/runewm/config; chown -R tess:tess /home/tess")
    v.run("(printf 'wallpaper = /etc/runewm/login-0123456789abcdef.png\\nwallpaper_as = picture\\nsnow = off\\nlock_dim = 0\\npicture\\n'; cat /home/tess/red.png) | runewm-login wear; systemctl restart runewm-login")
    login_screen(v)
    until("the red picture", lambda: corner(v)[0] > 200)
    v.type("runes\n")
    end, least = time.time() + 5, 255
    while time.time() < end:
        least = min(least, corner(v)[0])
    inside(v, "tess")
    assert least > 200 and corner(v)[0] > 200, least


def test_two_people(v):
    login_screen(v)
    v.type("runes\n")
    inside(v, "tess")
    hers, pid = front(v), v.run("pgrep -u tess -x runewm")
    talk(v, "tess", "do", "lock")
    until("the lock", lambda: "gate" in talk(v, "tess", "state"))
    v.key("ctrl", "alt", "f1")
    login_screen(v)
    # looking through the people isn't a wrong password: a few of those would lock an account
    for _ in range(4):
        click(v, "gate-person1"), until("Ann", lambda: comes(v)[0] == "ann")
        click(v, "gate-person-1"), until("Tess", lambda: comes(v)[0] == "tess")
    time.sleep(3)
    assert "V" not in v.run("faillock --user tess; faillock --user ann").replace("Valid", ""), v.run("faillock --user tess; faillock --user ann")
    click(v, "gate-person1")
    until("Ann", lambda: comes(v)[0] == "ann")
    v.type("runes\n")
    inside(v, "ann")
    assert front(v) not in ("tty1", hers) and v.run("pgrep -u tess -x runewm") == pid, "both are there"
    # Tess comes back to what she left open, and the login screen was enough
    v.key("ctrl", "alt", "f1")
    login_screen(v)
    assert comes(v)[0] == "ann"
    click(v, "gate-person-1")
    until("Tess", lambda: comes(v)[0] == "tess")
    v.type("runes\n")
    until("her console", lambda: front(v) == hers)
    assert v.run("pgrep -u tess -x runewm") == pid
    until("no second password", lambda: "gate" not in talk(v, "tess", "state"))
    # the one who isn't in front ends: nobody notices
    v.run("pkill -u ann -x runewm"), time.sleep(1)
    assert front(v) == hers
    fine(v)


def test_switch_user(v):
    """the entry in the power menu: the desktop is locked, and the login screen is in front"""
    login_screen(v)
    v.type("runes\n")
    inside(v, "tess")
    hers = front(v)
    talk(v, "tess", "do", "power")
    until("the entry", lambda: "Switch user" in talk(v, "tess", "state"))
    talk(v, "tess", "do", "user")
    login_screen(v)
    assert "gate waiting" in talk(v, "tess", "state"), "hers is locked"
    v.key("ctrl", "alt", hers.replace("tty", "f"))
    until("her console", lambda: front(v) == hers)
    assert "gate waiting" in talk(v, "tess", "state"), "still locked"
    v.key("ctrl", "alt", "f1")
    login_screen(v)
    v.type("runes\n")
    until("her console", lambda: front(v) == hers)
    until("no second password", lambda: "gate" not in talk(v, "tess", "state"))


def test_wear(v):
    """the login screen looks like somebody's desktop, whatever they send"""
    login_screen(v)
    v.run("printf 'wallpaper = plain\\nbackground = #ffffff\\nlock_dim = 0\\n' | runewm-login wear; runewm-login auto tess")
    assert v.run("cat /etc/runewm/login.conf").splitlines() == ["auto_login = tess", "wallpaper = plain", "background = #ffffff", "lock_dim = 0"]
    assert "isn't for" in v.run("echo 'start = touch /tmp/evil' | runewm-login wear"), "programs aren't a look"
    v.run("runewm-login auto off; systemctl restart runewm-login")
    login_screen(v)
    until("a white screen", lambda: bright(v) > 150)
    v.run("runewm-login wear < /dev/null; systemctl restart runewm-login")
    login_screen(v)
    until("the usual one", lambda: bright(v) < 60)
    # a picture comes as bytes, gets a name that says so, and goes when another look comes
    name = "login-0123456789abcdef.png"
    red = "magick -size 64x36 xc:#ff2020 png:-"
    look = f"wallpaper = /etc/runewm/{name}\\nwallpaper_as = picture\\nlock_dim = 0\\npicture\\n"
    v.run(f"(printf '{look}'; {red}) | runewm-login wear; systemctl restart runewm-login")
    assert sorted(v.run("ls /etc/runewm").split()) == [name, "login.conf"], v.run("ls -l /etc/runewm")
    login_screen(v)

    until("the red picture", lambda: corner(v)[0] > 200 and corner(v)[1] < 60)
    for bad in (f"(printf '{look}'; echo no picture)", f"printf 'wallpaper = /etc/runewm/{name}'", f"(printf 'wallpaper = /etc/shadow\\npicture\\n'; {red})",
                f"(printf 'wallpaper = /etc/runewm/../{name}\\npicture\\n'; {red})", f"(printf 'snow = off\\npicture\\n'; {red})"):
        assert "picture" in v.run(f"{bad} | runewm-login wear"), bad
    assert sorted(v.run("ls /etc/runewm").split()) == [name, "login.conf"] and v.run("tail -1 /etc/runewm/login.conf") == "lock_dim = 0"
    v.run("runewm-login wear < /dev/null")
    assert v.run("ls /etc/runewm").split() == ["login.conf"]
    assert "nobody here" in v.run("runewm-login auto ghost")
    assert "root" in v.run("setpriv --reuid 1000 --clear-groups runewm-login wear < /dev/null")
    # whoever may change the look can't open sessions with that
    for what in ("--session-auto 5 root", "--session 5 root", "--greeter 5", ""):
        assert "not this way" in v.run(f"PKEXEC_UID=1000 runewm-login {what} < /dev/null"), what


def test_crashes(v):
    """whatever ends without being asked: there is always a way to log in"""
    login_screen(v)
    v.type("rune")
    v.run("pkill -KILL -u runewm-login -x runewm")
    until("a new one", lambda: gate(v) and gate(v)[:2] == ["waiting", "0"])
    v.type("runes\n")
    inside(v, "tess")
    v.run("pkill -KILL -u tess -x runewm")
    login_screen(v)
    v.type("runes\n")
    inside(v, "tess")
    # the service itself: whoever is working doesn't notice
    pid, vt = v.run("pgrep -u tess -x runewm"), front(v)
    v.run("systemctl kill -s KILL runewm-login")
    until("the service", lambda: "is on console" in said(v), 15)
    time.sleep(1)
    assert front(v) == vt and v.run("pgrep -u tess -x runewm") == pid
    # the new one doesn't know her, and still brings her back
    v.key("ctrl", "alt", "f1")
    login_screen(v)
    v.type("runes\n")
    until("her console", lambda: front(v) == vt)
    assert v.run("pgrep -u tess -x runewm") == pid
    v.key("ctrl", "alt", "backspace")
    login_screen(v)
    v.type("runes\n")
    inside(v, "tess")
    # stopping it ends everything it has started
    v.run("systemctl stop runewm-login")
    until("the desktop to go with it", lambda: not v.run("pgrep -u tess -x runewm"))
    v.run("systemctl start runewm-login")
    login_screen(v)


# it is stopped so early that X11 may still be starting
test_crashes.expected = ["Xwayland terminated"]


def test_hanging_desktop(v):
    """a desktop that never shows anything: Ctrl+Alt+F1 still works"""
    v.run("printf '[Desktop Entry]\\nName=Hangs\\nExec=/usr/bin/sleep 1000\\n' > /usr/share/wayland-sessions/broken.desktop")
    v.run("systemctl restart runewm-login")
    login_screen(v)
    v.key("tab"), v.key("ret"), time.sleep(.3), v.key("up"), v.key("ret")
    until("the one that hangs", lambda: comes(v)[1] == "broken")
    v.type("runes\n")
    until("its console", lambda: front(v) == "tty2")
    time.sleep(1)
    v.key("ctrl", "alt", "f1")
    until("the way back", lambda: front(v) == "tty1", 15)
    login_screen(v, 25)


def test_gives_up(v):
    """nothing works at all: then the text console is there"""
    login_screen(v)
    v.run("systemctl stop runewm-login; rm /usr/bin/runewm; ln -s /usr/bin/false /usr/bin/runewm; systemctl start runewm-login")
    until("the text console", lambda: v.run("systemctl is-active getty@tty1") == "active", 30)
    assert "again and again" in said(v)
    until("a login on it", lambda: "login:" in v.run("cat /dev/vcs1"))


def test_auto_login(v):
    login_screen(v)
    v.run("systemctl stop runewm-login; mkdir -p /etc/runewm; echo 'auto_login = ann' > /etc/runewm/login.conf; systemctl start runewm-login")
    inside(v, "ann")
    v.key("ctrl", "alt", "backspace")
    # only at the start: whoever logs out wants to be out
    login_screen(v)
    time.sleep(1)
    assert front(v) == "tty1"
    # somebody who isn't there, or isn't allowed
    for name, before in (("nobody-like-this", "true"), ("ann", "touch /run/nologin; usermod -e 1 ann"), ("../../etc", "true")):
        v.run(f"systemctl stop runewm-login; {before}; echo 'auto_login = {name}' > /etc/runewm/login.conf; systemctl start runewm-login")
        login_screen(v)
        assert front(v) == "tty1" and not v.run("pgrep -u ann -x runewm"), name


def test_use_and_leave(v):
    """changing the login screen of a PC, and changing it back"""
    link = lambda: v.run("readlink /etc/systemd/system/display-manager.service").rsplit("/", 1)[-1]
    login_screen(v)
    v.run("rm /etc/systemd/system/display-manager.service; systemctl daemon-reload; systemctl enable greetd")
    assert link() == "greetd.service"
    assert "greetd" in v.run("runewm-login use"), "it says how to go back"
    assert link() == "runewm-login.service"
    v.run("runewm-login use")
    assert link() == "runewm-login.service" and v.run("cat /var/lib/runewm-login/before").split()[0] == "greetd.service", "twice doesn't forget the first"
    v.run("runewm-login leave")
    assert link() == "greetd.service"
    v.run("systemctl disable greetd; systemctl set-default multi-user.target")
    v.run("runewm-login use")
    assert link() == "runewm-login.service" and v.run("systemctl get-default") == "graphical.target"
    v.run("runewm-login leave")
    assert not link() and v.run("systemctl get-default") == "multi-user.target"
    assert "root" in v.run("setpriv --reuid 1000 --clear-groups runewm-login use; setpriv --reuid 1000 --clear-groups runewm-login"), "only root"


def test_a_program_asks(v):
    """pkexec, the real polkit and the real password: RuneWM asks, and what is wanted happens or doesn't"""
    login_screen(v)
    v.run("gpasswd -a tess wheel")
    v.type("runes\n")
    inside(v, "tess")
    state = lambda: talk(v, "tess", "state")
    says = lambda: next((l.split(" ", 3)[1:] for l in state().splitlines() if l.startswith("gate ")), None)

    def want(what):
        talk(v, "tess", "do", "run", "pkexec", "touch", what)
        until("the question", lambda: "asking " in state())

    until("RuneWM to be known", lambda: v.run("pgrep -x polkitd"))
    time.sleep(1)
    want("/run/first")
    assert "/usr/bin/touch /run/first" in state() and "asking-by asked by pkexec" in state(), state()
    v.type("wrong\n")
    until("no", lambda: says()[0] == "wrong", 15)
    assert not v.run("ls /run/first 2>/dev/null")
    v.type("runes\n")
    until("it to happen", lambda: v.run("ls /run/first 2>/dev/null"), 15)
    until("the desktop", lambda: "asking" not in state())
    # one that is left is not a wrong password: five of them would lock the account
    tries = lambda: v.run("faillock --user tess | grep -c V").strip()
    before = tries()
    for n in range(5):
        want(f"/run/no{n}")
        v.key("esc")
        until("the desktop", lambda: "asking" not in state())
    time.sleep(3)
    assert not v.run("ls /run/no* 2>/dev/null") and tries() == before, (before, tries(), v.run("faillock --user tess"))
    want("/run/last"), v.type("runes\n")
    until("it to happen", lambda: v.run("ls /run/last 2>/dev/null"), 15)
    fine(v)


def lit(v):
    """the current workspace in our bar"""
    v.qmp("screendump", filename=str(v.d / "s.ppm"))
    _, size, _, body = (v.d / "s.ppm").read_bytes().split(b"\n", 3)
    return sum(body[(20 * int(size.split()[0]) + 57) * 3:][:3]) > 500


def nap(v, how=None):
    """Real sleep up to the point where the PC itself would go off: programs stand still, and the devices are put to sleep and forget
    everything. Then the kernel wakes it up by itself."""
    v.run("echo devices > /sys/power/pm_test; echo 1 > /sys/module/suspend/parameters/pm_test_delay; echo s2idle > /sys/power/mem_sleep")
    before = v.run("cat /sys/power/suspend_stats/success")
    how() if how else v.run("systemctl suspend")
    until("waking up", lambda: v.run("cat /sys/power/suspend_stats/success") != before, 25)


def test_sleep(v):
    login_screen(v), v.type("runes\n"), inside(v, "tess")
    state = lambda: talk(v, "tess", "state")
    locked = lambda: any(l.startswith("gate ") for l in state().splitlines())
    v.run("D=/run/user/1000; runuser -u tess -- env HOME=/home/tess XDG_RUNTIME_DIR=$D WAYLAND_DISPLAY=$(ls $D | grep -m1 -x 'wayland-[0-9]') LIBGL_ALWAYS_SOFTWARE=1 "
          "setsid kitty --config NONE -T one sh -c 'while read -r l; do echo \"$l\" >> /tmp/typed; done' >/dev/null 2>&1 &")
    until("kitty", lambda: "win" in state())
    count = lambda: int(v.run("grep -c . /tmp/typed 2>/dev/null") or 0)

    def works(what):
        until(f"the picture after {what}", lambda: lit(v))
        n = count()
        v.type("hi\n")
        until(f"typing after {what}", lambda: count() == n + 1)
        # and things move: a frame that got lost would be the last one
        here = corner(v)
        v.key("meta_l", "3"), time.sleep(.5), v.key("meta_l", "1")
        until(f"the workspace after {what}", lambda: "workspace 1\n" in state() and corner(v) == here)

    works("login")
    talk(v, "tess", "do set lock_sleep on")
    nap(v)
    assert locked(), "the desktop can be seen after waking up"
    until("the lock screen", lambda: bright(v) > 10)
    v.type("runes\n")
    until("the desktop", lambda: not locked(), 15)
    works("sleep")
    talk(v, "tess", "do set lock_sleep off")
    for _ in range(2):
        nap(v)
        works("more sleep")
    # the monitor isn't there when it wakes up
    port = "/sys/class/drm/card0-Virtual-1/status"
    v.run(f"echo off > {port}; udevadm trigger --action=change /sys/class/drm/card0")
    nap(v)
    v.run(f"echo detect > {port}; udevadm trigger --action=change /sys/class/drm/card0")
    works("sleep without a monitor")


test_sleep.pc = dict(sleeps=True)


def test_lid_sleeps(v):
    """closing a laptop puts it to sleep, and whoever opens it has to know the password"""
    does = v.laptop()
    login_screen(v), v.type("runes\n"), inside(v, "tess")
    talk(v, "tess", "do set lock_sleep on")
    locked = lambda: any(l.startswith("gate ") for l in talk(v, "tess", "state").splitlines())
    nap(v, lambda: does("lid", 1))
    assert locked(), "the desktop can be seen after opening it"
    does("lid", 0)
    until("the lock screen", lambda: bright(v) > 10)
    v.type("runes\n")
    until("the desktop", lambda: not locked() and lit(v), 15)


test_lid_sleeps.pc = dict(sleeps=True)


def test_power_off(v):
    """the button works without anybody being logged in"""
    login_screen(v)
    click(v, "gate-shut-down")
    time.sleep(.3)
    assert gate(v)[0] == "waiting"
    v.button(True), v.button(False)
    until("it to be off", lambda: v.p.poll() is not None, 25)
    v.off = True


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.systemd = True
