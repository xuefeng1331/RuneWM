"""Menus, clipboard, drag and drop, input methods, notifications, lock, screenshots: step 6 of the plan."""

import os
import shutil
import signal
import subprocess
import time

from nest import KEYS, LEFT, MIDDLE, RIGHT


def by(wins):
    return {w.title: w for w in wins}


def popups(n):
    found = [tuple(map(int, l.split()[1:])) for l in n.msg("state").splitlines() if l.startswith("popup ")]
    return [p for p in found if p[2]]


def notes(n):
    out = {}
    for l in n.msg("state").splitlines():
        if l.startswith("note"):
            f = l.split(" ", 6)
            buttons = [tuple(map(int, b.split(","))) for b in f[5].split(";") if b]
            out[int(f[0][4:])] = (*map(int, f[1:5]), f[6], buttons)
    # one that isn't drawn yet has no size
    return out if all(o[3] for o in out.values()) else time.sleep(.02) or notes(n)


def run(n, *command, **more):
    return subprocess.run(command, env=n.env, capture_output=True, timeout=10, **more)


def notify(n, *args, id=0, actions="[]", hints="{}", timeout=-1):
    app, summary, body = args
    out = run(n, "gdbus", "call", "--session", "-d", "org.freedesktop.Notifications", "-o", "/org/freedesktop/Notifications",
              "-m", "org.freedesktop.Notifications.Notify", "--", app, str(id), "", summary, body, actions, hints, str(timeout), text=True)
    assert out.returncode == 0, out.stderr
    return int(out.stdout.split()[1].strip(",)"))


def bus_ready(n):
    n.until(lambda: b"org.freedesktop.Notifications" in run(n, "busctl", "--user", "list").stdout, "the notification service")


def test_menus(n):
    n.app("a")
    n.app("b", "--menu", "900,1000")
    n.settle()
    n.click(1500, 500)
    n.hears("b", "menu open")
    x, y, w, h = n.until(lambda: popups(n), "the menu")[0]
    assert 0 <= x and x + w <= 1920 and 0 <= y and y + h <= 1080, (x, y, w, h)
    # by mouse, then by keyboard
    n.click(x + w / 2, y + h - 20)
    n.until(lambda: any(l.startswith("chose") for l in n.heard("b")), "a choice")
    n.until(lambda: not popups(n), "the menu to close")
    n.click(1500, 500)
    n.until(lambda: popups(n), "the menu again")
    n.keys("down"), n.keys("enter")
    n.until(lambda: len([l for l in n.heard("b") if l.startswith("chose")]) == 2, "a choice by keyboard")
    # a click on another app closes it, and that app can be used at once
    n.click(1500, 500)
    n.until(lambda: popups(n), "the menu")
    n.click(300, 300)
    n.until(lambda: not popups(n), "the menu to close")
    n.click(301, 301)
    n.hears("a", "pressed 1 291 261")
    n.keys("w")
    n.hears("a", "down w")
    # so does a shortcut that leaves, and the owner dying
    n.click(1500, 500)
    n.until(lambda: popups(n), "the menu")
    n.keys("super", "2")
    n.settle()
    n.keys("super", "1")
    n.settle()
    n.until(lambda: not popups(n), "the menu to be gone")
    n.click(1500, 500)
    n.until(lambda: popups(n), "the menu")
    n.apps["b"].kill()
    n.until(lambda: len(n.state()) == 1, "b to go")
    n.keys("e")
    n.hears("a", "down e")


def test_clipboard(n):
    n.app("a", "--entry")
    n.spawn(["wl-copy", "from outside"])
    time.sleep(.2)
    assert run(n, "wl-paste", "-n").stdout == b"from outside"
    n.keys("ctrl", "v")
    n.hears("a", "text from outside")
    n.keys("ctrl", "a"), n.keys("h"), n.keys("i"), n.keys("ctrl", "a"), n.keys("ctrl", "c")
    n.until(lambda: run(n, "wl-paste", "-n").stdout == b"hi", "the app's own copy")
    n.app("b", "--entry")
    n.keys("ctrl", "v")
    n.hears("b", "text hi")
    n.spawn(["wl-copy", "-p", "middle"])
    time.sleep(.2)
    b = by(n.settle())["b"]
    n.click((b.x + 5) * 10, (b.y + 1) * 20 + 17, MIDDLE)
    n.until(lambda: any("middle" in l for l in n.heard("b")), "a middle click paste")


def test_drag_and_drop(n):
    n.app("a", "--drag", "cargo")
    n.app("b", "--drop")
    n.settle()
    n.drag((300, 300), (1500, 500), pause=.05)
    n.hears("b", "dropped cargo")
    n.hears("a", "drag ends")
    # let go over nothing, and over our own frame
    for target in [(1500, 5), (965, 500)]:
        count = len([l for l in n.heard("a") if l == "drag cancelled"])
        n.drag((300, 300), target, pause=.05)
        n.until(lambda: len([l for l in n.heard("a") if l == "drag cancelled"]) > count, "the drag to be cancelled")
    n.click(400, 400)
    n.hears("a", "pressed 1 390 360")
    # the source dies with the drag in the air
    n.go(300, 300)
    n.msg("button", LEFT, 1)
    for x in (400, 900, 1300):
        time.sleep(.05)
        n.go(x, 500)
    n.until(lambda: len([l for l in n.heard("a") if l == "drag begins"]) == 4, "the drag")
    n.apps["a"].kill()
    n.until(lambda: len(n.state()) == 1, "a to go")
    n.go(1400, 500)
    n.msg("button", LEFT, 0)
    n.settle()
    n.click(700, 700)
    n.hears("b", "pressed 1 690 660")


def test_chinese_and_vietnamese(n):
    conf = n.dir / "home/.config/fcitx5"
    conf.mkdir(parents=True)
    (conf / "profile").write_text(
        "[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=pinyin\n"
        + "".join(f"[Groups/0/Items/{i}]\nName={im}\nLayout=\n" for i, im in enumerate(["keyboard-us", "pinyin", "bamboo"]))
        + "[GroupOrder]\n0=Default\n")
    n.app("a", "--entry")
    n.spawn(["/usr/bin/fcitx5"])
    n.until(lambda: run(n, "fcitx5-remote").stdout.strip() in (b"1", b"2"), "fcitx")

    def use(method):
        n.until(lambda: run(n, "fcitx5-remote", "-s", method) and run(n, "fcitx5-remote", "-n").stdout.strip() == method.encode(), method)
    use("pinyin")
    n.keys(*"n"), n.keys("i"), n.keys("h"), n.keys("a"), n.keys("o")
    x, y, w, h = n.until(lambda: [p for p in popups(n) if p[2] > 100], "the list of characters")[0]
    # under the text, not on it
    top = n.win("^a$").content[1]
    assert w < 900 and h < 100 and top + 15 < y < top + 60 and x < 100, (x, y, w, h)
    n.keys("space")
    n.hears("a", "text 你好")
    use("bamboo")
    for k in "vieejt":
        n.keys(k)
    n.keys("space")
    n.until(lambda: any(l.startswith("text 你好việt") for l in n.heard("a")), "Vietnamese")
    # in the last corner of the screen there is only room above the text
    n.apps["a"].kill()
    n.app("corner", "--entry", "--corner")
    use("pinyin")
    n.keys(*"nihao")
    x, y, w, h = n.until(lambda: [p for p in popups(n) if p[2] > 100], "the list of characters again")[0]
    text = n.win("corner").content
    assert x + w <= 1920 and y + h < text[1] + text[3] - 10 and y > 900, (x, y, w, h)
    n.keys("space")
    n.hears("corner", "text 你好")
    # shortcuts still work with it on
    n.keys("super", "2")
    n.settle()
    assert n.ws == 2


def test_notifications(n):
    bus_ready(n)
    n.app("a")
    spy = n.spawn(["gdbus", "monitor", "--session", "-d", "org.freedesktop.Notifications"])
    heard = lambda what: n.until(lambda: what in n.log.read_text(), what)
    time.sleep(.3)
    one = notify(n, "Mail", "Two <b>new</b> letters", "From 雪風 &amp; friends " * 12, timeout=1000)
    assert "Mail" in notes(n)[one][4] and "Two new letters" in notes(n)[one][4], notes(n)
    two = notify(n, "Chat", "Call", "", actions="['default','Open','yes','Answer','no','Hang up']", hints="{'urgency': <byte 2>}")
    n.settle()
    x, y, w, h, text, _ = notes(n)[two]
    assert y == notes(n)[one][1] + notes(n)[one][3] + 8 and "[Answer]" in text and "Open" not in text, notes(n)
    heard(f"NotificationClosed (uint32 {one}, uint32 1)")
    x, y, w, h, text, buttons = notes(n)[two]
    assert y == n.top * 20 + 8 and len(buttons) == 2
    n.click(*buttons[1])
    heard(f"ActionInvoked (uint32 {two}, 'no')"), heard(f"NotificationClosed (uint32 {two}, uint32 2)")
    assert not notes(n)
    three = notify(n, "", "a", "")
    assert notify(n, "", "b", "", id=three) == three and len(notes(n)) == 1 and "b" in notes(n)[three][4]
    run(n, "gdbus", "call", "--session", "-d", "org.freedesktop.Notifications", "-o", "/org/freedesktop/Notifications",
        "-m", "org.freedesktop.Notifications.CloseNotification", str(three))
    heard(f"NotificationClosed (uint32 {three}, uint32 3)")
    four = notify(n, "x", "click me", "", actions="['default','Open']")
    n.settle()
    x, y, w, h, *_ = notes(n)[four]
    n.click(x + 50, y + 30)
    heard(f"ActivationToken (uint32 {four}, "), heard(f"ActionInvoked (uint32 {four}, 'default')")
    # the click was not for the app below
    assert not any("pressed" in l for l in n.heard("a"))
    spy.terminate()


def test_notification_flood(n):
    bus_ready(n)
    for i in range(30):
        n.spawn(["/usr/bin/notify-send", "-a", "\x1b" * 50, "S" * 3000, "漢" * 5000 + "\n" * 500])
    n.until(lambda: len(notes(n)) == 20, "twenty cards")
    time.sleep(.5)
    n.shot(n.dir / "x.png")
    assert len(notes(n)) == 20


def test_lock(n):
    conf = n.dir / "home/.config/hypr"
    conf.mkdir(parents=True)
    (conf / "hyprlock.conf").write_text("general {\n immediate_render = true\n}\nbackground {\n monitor =\n color = rgb(00ff00)\n}\nanimations {\n enabled = false\n}\n")
    # never Enter in here: a wrong password counts against the real account
    n.app("a", "--color", "#ff0000")
    n.settle()
    locked = lambda: n.state() and "locked" in n.raw
    lock = n.spawn(["/usr/bin/hyprlock"])
    n.until(lambda: locked() and n.pixel(300, 300) == (0, 255, 0), "the lock screen", 15)
    count = len(n.heard("a"))
    n.keys("x"), n.keys("super", "q"), n.keys("super", "2"), n.keys("super", "space"), n.keys("ctrl", "alt", "backspace")
    n.click(300, 300), n.click(15, 10)
    n.msg("key", KEYS["super"], 1), n.msg("axis", 1), n.msg("key", KEYS["super"], 0)
    time.sleep(.3)
    n.state()
    assert n.ws == 1 and len(n.state()) == 1 and "menu" not in n.raw
    assert not [l for l in n.heard("a")[count:] if not l.startswith(("active 0", "leave"))], n.heard("a")[count:]
    # the lock dies: still locked, and nothing to see
    lock.kill()
    lock.wait()
    time.sleep(.3)
    assert locked() and n.pixel(300, 300) == (0x0b, 0x0e, 0x14), n.pixel(300, 300)
    # a new one can take over, and unlock
    lock = n.spawn(["/usr/bin/hyprlock"])
    n.until(lambda: n.pixel(300, 300) == (0, 255, 0), "the lock screen again", 15)
    lock.send_signal(signal.SIGUSR1)
    n.until(lambda: not locked(), "the screen to unlock")
    n.go(301, 301)
    n.until(lambda: n.pixel(700, 700) == (255, 0, 0), "the app to be back")
    n.keys("z")
    n.hears("a", "down z")


test_lock.needs = ["hyprlock"]


def test_screenshots(n):
    shutil.copy("/usr/bin/notify-send", n.dir / "bin/notify-send")
    bus_ready(n)
    n.app("a", "--color", "#ff0000")
    n.app("b", "--color", "#0000ff")
    n.settle()
    folder = n.dir / "home/Screenshots"

    def newest(count):
        def look():
            files = sorted(folder.glob("*.png")) if folder.exists() else []
            return files if len(files) == count and "Saved" in str(notes(n)) else None
        file = n.until(look, f"picture {count}")[-1]
        out = subprocess.run(["magick", file, "-format", "%w %h %[hex:p{100,100}]", "info:"], capture_output=True, text=True, check=True)
        for id in notes(n):
            run(n, "gdbus", "call", "--session", "-d", "org.freedesktop.Notifications", "-o", "/org/freedesktop/Notifications",
                "-m", "org.freedesktop.Notifications.CloseNotification", str(id))
        time.sleep(1)  # one name a second
        return out.stdout
    n.keys("shift", "sysrq")
    assert newest(1).startswith("1920 1080 FF0000")
    assert run(n, "wl-paste", "-t", "image/png").stdout.startswith(b"\x89PNG")
    n.keys("ctrl", "sysrq")
    # the window with its frame, without the gap around it
    (w, h, color), (_, _, wide, tall) = newest(2).split(), n.win("^b$").area
    assert wide - 8 <= int(w) <= wide and tall - 8 <= int(h) <= tall and color.startswith("0000FF"), (w, h, color)
    n.keys("super", "shift", "s")
    time.sleep(.6)
    n.drag((200, 200), (500, 400))
    assert newest(3).startswith("301 201 FF0000")  # slurp counts both ends
    # Escape means no picture and no message
    n.keys("sysrq")
    time.sleep(.6)
    n.keys("esc")
    time.sleep(.3)
    assert len(list(folder.glob("*"))) == 3 and not notes(n)
    # the settings can be in a picture, too: all of the screen, only them, and a part that goes over them
    n.keys("super", "comma")
    n.until(lambda: n.menu(), "the settings")
    n.still()
    x, y, w, h = map(int, n.raw_line("menu")[2:])
    n.keys("shift", "sysrq")
    assert newest(4).startswith("1920 1080") and n.menu()
    n.keys("ctrl", "sysrq")
    assert newest(5).startswith(f"{w} {h} "), (w, h)
    n.keys("sysrq")
    time.sleep(.6)
    n.drag((x + 50, y + 50), (x + 350, y + 250))
    assert newest(6).startswith("301 201 "), "a part of the settings"
    # Escape is for the one who asks for the part, and the next one for the settings
    n.keys("sysrq")
    time.sleep(.6)
    n.keys("esc")
    time.sleep(.3)
    assert n.menu() and len(list(folder.glob("*"))) == 6
    n.keys("esc")
    n.until(lambda: not n.menu(), "the settings to close")
    n.keys("q")
    n.until(lambda: any("down q" in n.heard(t) for t in "ab"), "the keyboard to be back")


def test_screen_recorders(n):
    n.app("a", "--color", "#ff0000")
    n.settle()
    kid = n.spawn(["/usr/bin/python3", os.path.join(os.path.dirname(__file__), "copier.py")])
    for i in range(3):
        n.until(lambda: n.log.read_text().count("copier waits 64 32") > i, "the copier to wait")
        n.go(500 + i * 20, 500)
        n.until(lambda: n.log.read_text().count("copier got 0000ff") > i, "a picture")
    assert kid.wait(3) == 0
    bad = n.spawn(["/usr/bin/python3", os.path.join(os.path.dirname(__file__), "copier.py"), "bad"])
    n.go(400, 400), n.go(401, 401)
    n.until(lambda: "protocol error" in n.log.read_text(), "the bad buffer to be refused")
    assert bad.wait(3) == 1
    n.settle()


def test_show_desktop(n):
    n.app("a")
    n.app("b")
    n.settle()
    n.keys("super", "d")
    assert not any("visible" in w.flags for w in n.settle())
    n.keys("super", "d")
    assert all("visible" in w.flags for w in n.settle())
    # a new window or an app asking for attention ends it
    n.keys("super", "d")
    n.app("c")
    assert all("visible" in w.flags for w in n.settle())


def test_chromium(n):
    page = n.dir / "page.html"
    page.write_text("""<title>page</title><body style="margin:0"><select id=s style="position:absolute;left:0;top:0;width:200px;height:60px">
        <option>one<option>two</select><input id=i style="position:absolute;left:300px;top:0;height:60px">
        <script>i.oninput=()=>document.title="typed "+i.value;s.onchange=()=>document.title="chose "+s.value</script>""")
    n.spawn(["/usr/bin/chromium", "--no-first-run", "--ozone-platform=wayland", f"--user-data-dir={n.dir}/chromium",
             "--password-store=basic", page.as_uri()])
    titled = lambda what: n.until(lambda: any(w.title.startswith(what) for w in n.state()), what, 20)
    titled("page")
    time.sleep(1)
    n.click(400, 160)
    n.keys("h"), n.keys("i")
    titled("typed hi")
    n.click(100, 160)
    n.until(lambda: popups(n), "the list")
    n.keys("down"), n.keys("enter")
    titled("chose two")
    n.until(lambda: not popups(n), "the list to close")
    n.keys("ctrl", "n")
    n.until(lambda: len(n.settle()) == 2, "a second window")


test_chromium.needs = ["chromium"]
