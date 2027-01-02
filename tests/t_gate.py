"""The lock screen of our own. The one who checks the password is a stand-in: see PAM in nest.py."""
import subprocess
import time

from nest import KEYS, fakes

LOOK = "start =\nwallpaper = plain\nsnow = off\nicons = off\nanimations = off\nrepeat_delay = 2000\n"


def gate(n):
    """how it is, how many letters there are, and what it says"""
    line = next((l for l in n.msg("state").splitlines() if l.startswith("gate ")), None)
    if not line:
        return None
    _, state, letters, *says = line.split(" ", 3)
    return state, int(letters), says[0] if says else ""


def spot(n, name):
    # they have a place once they are drawn
    n.until(lambda: f"\ngate-{name} " in n.msg("state"), f"{name} to be drawn")
    x, y, w, h = map(int, n.raw_line(f"gate-{name}")[1:])
    return x + w / 2, y + h / 2


def screen(n):
    n.msg("screenshot", n.dir / "whole.ppm")
    return hash((n.dir / "whole.ppm").read_bytes())


def stubs(n, line):
    path = n.dir / "stubs"
    return path.exists() and line in path.read_text().splitlines()


def write(n, text):
    for c in text:
        n.keys({" ": "space", "-": "minus", ".": "dot"}.get(c, c))


def lock(n):
    n.keys("super", "l")
    n.until(lambda: gate(n), "the lock")


def slow_pictures(n):
    for name in "magick", "convert":
        (n.dir / "bin" / name).write_text(f'#!/bin/sh\nsleep .5\nexec /usr/bin/{name} "$@"\n')
        (n.dir / "bin" / name).chmod(0o755)


def test_the_picture_is_there_at_once(n):
    """nobody sees a letter first and then themselves"""
    def first_and_later():
        keys = KEYS["super"], KEYS["l"]
        n.at_once(*(f"key {k} 1" for k in keys), f"screenshot {n.dir}/first.ppm", *(f"key {k} 0" for k in keys))
        time.sleep(.5), n.still(), n.at_once(f"screenshot {n.dir}/later.ppm")
        write(n, "runes"), n.keys("enter")
        n.until(lambda: not gate(n), "the desktop")
        # without the clock
        cut = lambda name: b"".join((n.dir / name).read_bytes()[-1920 * 1080 * 3:][(y * 1920 + 740) * 3:(y * 1920 + 1180) * 3] for y in range(480, 760))
        return cut("first.ppm"), cut("later.ppm")
    time.sleep(1.5)
    first, later = first_and_later()
    assert len(set(first)) > 20, "there is nothing at all"
    assert first == later, "it came later"
    assert first_and_later()[0] == later


def asked(n):
    path = n.dir / "asked"
    return path.read_text().splitlines() if path.exists() else []


def test_lock_and_unlock(n):
    n.app("secret")
    # without the bar, where numbers change all the time
    below = lambda: n.pixels(0, 100, 600, 300)
    before, shown = screen(n), below()
    lock(n)
    assert n.raw_line("locked"), "nothing says that it is locked"
    n.still()
    locked = screen(n)
    assert before != locked
    # nothing of the window can be seen, wherever it was
    heard = len(n.heard("secret"))
    write(n, "wrong")
    assert gate(n) == ("waiting", 5, ""), gate(n)
    n.keys("enter")
    n.until(lambda: gate(n)[0] == "wrong", "the answer")
    assert gate(n)[1:] == (0, "That doesn't open it. Try again"), gate(n)
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop"), n.still()
    assert below() == shown
    assert not [l for l in n.heard("secret")[heard:] if l.startswith(("down", "up"))], "the window heard the password"
    assert [l for l in asked(n) if l != "start"] == ["wrong", "runes"]
    # and it is a desktop again
    n.keys("a"), n.until(lambda: any(l.startswith("down a") for l in n.heard("secret")[heard:]), "the key to arrive")


def test_nothing_gets_past(n):
    w = n.app("below")
    lock(n)
    heard = len(n.heard("below"))
    # shortcuts, menus, clicks and the wheel
    for keys in [("super", "space"), ("super", "enter"), ("super", "q"), ("super", "2"), ("super", "comma"), ("alt", "tab"), ("super", "o"), ("super", "l"), ("ctrl", "alt", "backspace")]:
        n.keys(*keys)
    n.click(*w.middle), n.click(20, 10), n.click(1900, 10)
    n.go(1919, 0), n.go(0, 0)
    time.sleep(.3)
    assert not n.menu() and gate(n), "something opened"
    state = n.state()
    assert len(state) == 1 and n.ws == 1, state
    assert not [l for l in n.heard("below")[heard:] if l.startswith(("down", "up", "pressed", "released", "enter", "scroll", "motion"))], n.heard("below")[heard:]
    n.keys("esc"), write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")


def test_keys_of_the_field(n):
    lock(n)
    write(n, "abc"), n.keys("backspace")
    assert gate(n)[1] == 2
    n.keys("ctrl", "backspace")
    assert gate(n)[1] == 0
    write(n, "abc"), n.keys("esc")
    assert gate(n)[1] == 0
    # nothing typed is no try
    n.keys("enter"), time.sleep(.2)
    assert gate(n)[0] == "waiting" and asked(n) == ["start"]
    # far more than fits, and more than anybody types
    for _ in range(80):
        n.keys("a")
    assert gate(n)[1] == 80
    n.keys("ctrl", "u")
    write(n, "shift")
    n.keys("ctrl", "u"), n.msg("key", KEYS["shift"], 1), n.keys("r"), n.msg("key", KEYS["shift"], 0), n.keys("enter")
    n.until(lambda: "R" in asked(n), "a capital letter")


def test_what_pam_says(n):
    lock(n)
    write(n, "locked"), n.keys("enter")
    n.until(lambda: gate(n)[0] == "wrong", "the answer")
    assert gate(n)[2] == "The account is locked due to 3 failed logins. (9 minutes left to unlock)", gate(n)
    write(n, "code"), n.keys("enter")
    n.until(lambda: gate(n)[0] == "waiting" and gate(n)[1] == 0, "the second question")
    write(n, "42"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")


def test_a_hasty_hand(n):
    """typing goes on while the last one is still being checked"""
    lock(n)
    write(n, "slow"), n.keys("enter")
    assert gate(n)[0] == "checking", gate(n)
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")
    assert [l for l in asked(n) if l != "start"] == ["slow", "runes"]


def test_nobody_to_ask(n):
    """the one who checks dies again and again, and it stays locked but doesn't go mad"""
    lock(n)
    for _ in range(3):
        write(n, "gone"), n.keys("enter")
        n.until(lambda: gate(n)[0] == "wrong", "the end of it")
        assert gate(n)[2] == "The password can't be checked right now", gate(n)
    time.sleep(.5)
    assert len(asked(n)) <= 8, asked(n)
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")


def test_it_never_asks(n):
    """PAM says no before it has asked anything, and isn't bothered nonstop because of that"""
    (n.dir / "asked.closed").touch()
    lock(n)
    n.until(lambda: gate(n)[2] == "The account is locked", "the reason")
    time.sleep(.5)
    assert len(asked(n)) == 1, len(asked(n))
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n)[0] == "wrong", "the answer"), time.sleep(.5)
    assert len(asked(n)) <= 4 and gate(n), asked(n)
    # and once it is fine again, it opens
    (n.dir / "asked.closed").unlink()
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")


def test_a_late_answer(n):
    """the answer to an older lock comes when there is a new one"""
    n.until(lambda: "hold sleep delay" in n.asked(), "logind")
    lock(n)
    write(n, "late"), n.keys("enter")
    assert gate(n)[0] == "checking"
    say(n, "unlock"), n.until(lambda: not gate(n), "the desktop")
    lock(n), time.sleep(1.5)
    assert gate(n) and gate(n)[0] == "waiting", "the old answer opened it"
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")


def test_in_the_middle(n):
    """locked while a menu is open, while a window is dragged and while an app is full screen"""
    n.app("one")
    n.keys("super", "space"), n.until(n.menu, "the menu")
    say(n, "lock"), n.until(lambda: gate(n), "the lock")
    assert not n.menu()
    write(n, "runes"), n.keys("enter"), n.until(lambda: gate(n) is None, "the desktop")
    w = n.win("one")
    n.go(*w.middle), n.msg("key", KEYS["super"], 1), n.msg("button", 272, 1), n.go(500, 500)
    say(n, "lock"), n.until(lambda: gate(n), "the lock")
    n.go(900, 200), n.msg("button", 272, 0), n.msg("key", KEYS["super"], 0)
    write(n, "runes"), n.keys("enter"), n.until(lambda: gate(n) is None, "the desktop")
    heard = len(n.heard("one"))
    n.keys("super", "f"), n.until(lambda: "fullscreen 1" in n.heard("one")[heard:] or "full" in " ".join(n.win("one").flags), "a full screen")
    below = screen(n)
    lock(n), n.still()
    assert screen(n) != below
    n.keys("x"), n.keys("ctrl", "u"), write(n, "runes"), n.keys("enter"), n.until(lambda: gate(n) is None, "the desktop")
    n.keys("b"), n.until(lambda: "down b" in n.heard("one"), "the key to arrive")
    assert "down x" not in n.heard("one")


def test_scripts(n):
    """events, and the shortcuts that may do something on a locked screen"""
    home = n.dir / "home"
    lock(n), n.until((home / "was-locked").exists, "the event")
    n.keys("super", "p"), n.until((home / "played").exists, "the shortcut")
    n.keys("super", "x"), time.sleep(.3)
    assert not (home / "secret").exists() and gate(n)[1] == 0, gate(n)
    write(n, "runes"), n.keys("enter"), n.until((home / "was-opened").exists, "the other event")


def test_nobody_is_there(n):
    """the pointer stays away, a film behind the lock doesn't keep the screen on, and any key brings it back"""
    n.spawn(["/usr/bin/mpv", "--no-config", "--no-audio", "--really-quiet", "--loop", "av://lavfi:testsrc2=size=320x240:rate=30"])
    n.until(lambda: n.settle(), "the film")
    n.go(500, 500)
    lock(n), time.sleep(1.5)
    assert n.raw_line("cursor") == ["cursor", "false"], "the pointer came back by itself"
    n.go(600, 500), n.until(lambda: n.raw_line("cursor")[1] == "true", "the pointer")
    n.until(lambda: n.raw_line("dark")[1] == "true", "the dark", 8)
    n.keys("r"), n.until(lambda: n.raw_line("dark")[1] == "false", "the light")
    assert gate(n)[1] == 1
    write(n, "unes"), n.keys("enter"), n.until(lambda: not gate(n), "the desktop")
    # now it can be seen again, and keeps the screen on
    time.sleep(4)
    assert n.raw_line("dark")[1] == "false"


def test_buttons(n):
    lock(n)
    n.click(*spot(n, "restart"))
    n.still()
    assert not stubs(n, "systemctl reboot"), "one click is no wish"
    n.click(100, 100), n.click(*spot(n, "restart")), time.sleep(.2)
    assert not stubs(n, "systemctl reboot"), "the first one was long ago"
    n.click(*spot(n, "restart"))
    n.until(lambda: stubs(n, "systemctl reboot"), "the restart")
    # sleep does no harm
    n.click(*spot(n, "suspend"))
    n.until(lambda: stubs(n, "systemctl suspend"), "sleep")
    # with the keys: the field, sleep, restart, shut down
    n.keys("tab"), n.keys("tab")
    before = gate(n)
    n.keys("tab"), n.keys("tab"), write(n, "r")
    assert gate(n)[1] == before[1] + 1, "typing always goes to the field"


def test_other_locks(n):
    """a program can't take over from ours, and one that is set is used instead"""
    lock(n)
    n.expected.append("lock")
    other = n.spawn(["/usr/bin/hyprlock"])
    time.sleep(1)
    assert gate(n), "something else came in between"
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")
    (n.dir / "home/.config/runewm/config").write_text(LOOK + "lock = /usr/bin/touch locked\n")
    n.until(lambda: "touch" in n.msg("get", "lock"), "the other program")
    n.keys("super", "l")
    n.until((n.dir / "home/locked").exists, "the other lock")
    assert not gate(n)


test_other_locks.needs = ["hyprlock"]


def test_by_itself(n):
    """it locks when nobody is there, and for a moment nobody has to type anything"""
    n.until(lambda: gate(n), "the lock", 12)
    n.keys("a")
    n.until(lambda: gate(n) is None, "the desktop")
    assert not [l for l in asked(n) if l != "start"]


def test_looks(n):
    """every choice there is, on screens of any size"""
    config = n.dir / "home/.config/runewm/config"
    lock(n)
    write(n, "abcd")
    seen = {}
    look = LOOK.replace("plain", "stars")
    for line in ["", "lock_wallpaper = aurora", "lock_mask = nothing", "lock_mask = *", "lock_face = rune", "lock_face = off", "lock_power = off", "lock_text = Hello {user}",
                 "menu_frame = retro", "menu_frame = retro\nlock_title = RUNE", "lock_clock = runes", "lock_clock = lines", "lock_clock = hands", "lock_clock_place = off", "lock_place = topleft", "lock_dim = 90", "frame = double\nmenu_frame = double"]:
        was = n.log.read_text().count("new settings")
        config.write_text(look + line + "\n")
        n.until(lambda: n.log.read_text().count("new settings") > was, f"{line!r} to be read"), n.still()
        seen.setdefault(screen(n), []).append(line)
    # without a picture of whoever runs this it is the rune either way
    same = [lines for lines in seen.values() if len(lines) > 1 and lines != ["", "lock_face = rune"]]
    assert not same, f"these look the same: {same}"
    for lines, (w, h) in [("resolution = 1280x720", (1280, 720)), ("rotate = 90", (1080, 1920)), ("scale = 2.5", (768, 432)), ("resolution = 1280x720\nscale = 2.5", (512, 288))]:
        config.write_text(LOOK + f"{lines}\nlock_clock_size = 4\n")
        n.until(lambda: n.raw_line("screen")[1:] == [str(w), str(h)], lines), n.still()
        # what is right at the edge of a tiny screen is still on it
        for l in n.msg("state").splitlines():
            if l.startswith("gate-word"):
                name, x, y, ww, hh = l.split()
                assert 0 <= int(x) and 0 <= int(y) and int(x) + int(ww) <= w and int(y) + int(hh) <= h, f"{lines}: {l}"
    write(n, "x"), n.keys("ctrl", "u"), write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")


def test_a_picture_behind_it(n):
    """the lock screen has a picture of its own, and is closed from the first moment on"""
    file = n.dir / "home/red.png"
    subprocess.run(["magick", "-size", "3000x2000", "xc:#c81e1e", file], check=True)
    config = n.dir / "home/.config/runewm/config"
    behind = lambda: n.pixel(300, 900)
    config.write_text(LOOK + f"lock_dim = 0\nlock_wallpaper = {file}\nwallpaper_as = picture\n"), n.still()
    lock(n)
    n.until(lambda: behind()[0] > 180 and behind()[1] < 60, "the picture")
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "it to open")
    n.until(lambda: behind()[0] < 40, "the desktop")
    # another one while it is locked, one in letters, and one that can't be read
    lock(n)
    subprocess.run(["magick", "-size", "300x200", "xc:#1e1ec8", n.dir / "home/blue.png"], check=True)
    config.write_text(LOOK + f"lock_dim = 0\nlock_wallpaper = {n.dir}/home/blue.png\nwallpaper_as = picture\n")
    n.until(lambda: behind()[2] > 180 and behind()[0] < 60, "the other picture")
    config.write_text(LOOK + f"lock_dim = 0\nlock_wallpaper = {n.dir}/home/blue.png\n")
    n.until(lambda: len(set(n.pixels(200, 800, 200, 100))) > 3, "it in letters")
    config.write_text(LOOK + "lock_dim = 0\nlock_wallpaper = /no/such.png\n")
    n.until(lambda: "has another wallpaper" in n.log.read_text(), "a word about it")
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "it to open")


def test_moves(n):
    """with animations: it comes, shakes, and goes, and is quiet afterwards"""
    n.app("window")
    lock(n), n.still()
    write(n, "no"), n.keys("enter")
    n.until(lambda: gate(n)[0] == "wrong", "the answer"), n.still()
    n.msg("do", "set speed 0.3")
    write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop")
    half = screen(n)
    n.still()
    assert half != screen(n), "it was gone at once"
    n.msg("do", "set speed 1")
    # turned around on its way
    lock(n), write(n, "runes"), n.keys("enter")
    n.until(lambda: gate(n) is None, "the desktop"), n.keys("super", "l"), n.until(lambda: gate(n), "the lock again"), n.still()
    write(n, "runes"), n.keys("enter"), n.until(lambda: gate(n) is None, "the desktop")


def say(n, what):
    n.spawn(["dbus-send", "--session", "--print-reply", "--dest=org.freedesktop.login1", "/org/freedesktop/login1", "test.Say.Say", f"string:{what}"])


def test_logind(n):
    """loginctl can lock and unlock, and sleep waits for the lock"""
    n.until(lambda: "hold sleep delay" in n.asked(), "somebody to hold it")
    say(n, "lock"), n.until(lambda: gate(n), "the lock"), n.until(lambda: "locked True" in n.asked(), "logind to know")
    say(n, "unlock"), n.until(lambda: not gate(n), "the desktop"), n.until(lambda: "locked False" in n.asked(), "logind to know")
    assert "let go" not in n.asked()
    say(n, "sleep"), n.until(lambda: "let go" in n.asked(), "it to let go", 3)
    assert gate(n), "it sleeps, and isn't locked"
    say(n, "awake"), n.until(lambda: n.asked().count("hold sleep delay") == 2, "it to be held again")
    assert gate(n)
    write(n, "runes"), n.keys("enter"), n.until(lambda: not gate(n), "the desktop")
    # not wanted anymore
    (n.dir / "home/.config/runewm/config").write_text(LOOK + "lock_sleep = off\n")
    n.until(lambda: n.asked().count("let go") == 2, "it to let go")
    say(n, "sleep"), time.sleep(.4)
    assert not gate(n)


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.nest = dict(config=LOOK)
test_the_picture_is_there_at_once.nest = dict(config=LOOK, before=slow_pictures)
test_by_itself.nest = dict(config=LOOK + "lock_after = 0.05\nlock_grace = 20\n")
test_moves.nest = dict(config="start =\n")
test_logind.nest = test_a_late_answer.nest = test_in_the_middle.nest = dict(config=LOOK + "lock_sleep = on\n", before=fakes("logind"))
test_scripts.nest = dict(config=LOOK + "on = lock touch was-locked\non = unlock touch was-opened\nbind = locked super+p = run touch played\nbind = super+x = run touch secret\n")
test_nobody_is_there.nest = dict(config=LOOK + "lock_off = 0.05\n")
