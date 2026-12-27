"""Notifications: their looks, how long they stay, and when they don't come."""
import subprocess, time

NEW = "start =\nwallpaper = stars\nsnow = off\nanimations = off\nicons = off\n"


def send(n, *what):
    # right after the start, nobody may be there to take it
    n.until(lambda: subprocess.run(["/usr/bin/notify-send", *what], env=n.env, stderr=subprocess.DEVNULL).returncode == 0, "somebody to take the message")


def cards(n):
    """what each says, and where it is"""
    return [(l.split(" ", 6)[6] if len(l.split(" ", 6)) > 6 else "", tuple(map(int, l.split(" ")[1:5]))) for l in n.msg("state").splitlines() if l.startswith("note")]


def says(n):
    return [c[0].strip() for c in cards(n)]


def do(n, key, value):
    n.msg("do", "set", key, value)


def comes(n, text):
    n.until(lambda: any(text in s for s in says(n)), f"{text!r}, there is {says(n)}")


def picture(n):
    path = n.dir / "red.png"
    subprocess.run(["magick", "-size", "90x60", "xc:#ff2020", str(path)], check=True)
    return str(path)


def test_every_card(n):
    """each style in each place is on the screen, with and without a picture"""
    red = picture(n)
    pictures = ["off", "picture", "letters"]
    for i, style in enumerate(["card", "small", "line"]):
        for j, place in enumerate(["topright", "top", "topleft", "bottomright", "bottom", "bottomleft"]):
            do(n, "notes", place), do(n, "notes_style", style), do(n, "notes_picture", pictures[(i + j) % 3])
            do(n, "notes_countdown", ["off", "line", "letters"][(i + j) % 3]), do(n, "notes_width", ["240", "400", "720"][j % 3])
            n.msg("do", "notes", "clear"), n.until(lambda: not cards(n), "an empty screen")
            send(n, "-a", "mail", "-i", red, "A letter from far away, and its title is long", "It says a lot. " * 30)
            send(n, "-u", "critical", "Fire")
            n.until(lambda: len(cards(n)) == 2, "both")
            n.still()
            (_, a), (_, b) = cards(n)
            for x, y, w, h in a, b:
                assert x >= 0 and y >= 0 and x + w <= 1920 and y + h <= 1080 and w >= 240, (style, place, a, b)
                assert "bottom" in place or y >= 40, "it is on the bar"
            assert a[1] + a[3] <= b[1] or b[1] + b[3] <= a[1], (style, place, a, b)


def test_picture_is_there(n):
    red = picture(n)
    for style in "picture", "letters":
        do(n, "notes_picture", style)
        n.msg("do", "notes", "clear"), n.until(lambda: not cards(n), "an empty screen")
        send(n, "-i", red, "Red")
        comes(n, "Red"), n.still()
        x, y, w, h = cards(n)[0][1]
        n.until(lambda: any(r > 180 and g < 90 and b < 90 for r, g, b in n.pixels(x + 18, y + 16, 60, 60)), f"a red {style}")
    # one that is none doesn't hurt
    (n.dir / "bad.png").write_bytes(b"no picture")
    send(n, "-i", str(n.dir / "bad.png"), "Bad"), send(n, "-i", "no-such-icon-anywhere", "None")
    comes(n, "Bad"), comes(n, "None")


def test_it_waits_for_the_reader(n):
    do(n, "notes_time", "1")
    send(n, "Read me"), send(n, "Me too")
    comes(n, "Me too"), n.still()
    x, y, w, h = cards(n)[0][1]
    n.go(x + 40, y + h // 2)
    time.sleep(2)
    assert len(says(n)) == 2, "both stay while the pointer is on one"
    n.go(400, 900)
    time.sleep(.3)
    assert len(says(n)) == 2, "not at once"
    n.until(lambda: not says(n), "both to go", 4)


def test_how_many(n):
    do(n, "notes_most", "3")
    send(n, "-u", "critical", "Important")
    for i in range(6):
        send(n, f"number {i}")
    n.until(lambda: len(says(n)) == 3, f"three, there are {says(n)}")
    assert "Important" in says(n)[0] and "number 5" in says(n)[-1], says(n)
    # one for each program, and how many it stands for
    n.msg("do", "notes", "clear"), n.until(lambda: not cards(n), "an empty screen")
    do(n, "notes_group", "on")
    for i in range(3):
        send(n, "-a", "chat", f"message {i}")
    send(n, "-a", "mail", "a letter")
    comes(n, "a letter")
    assert says(n) == ["chat 3|message 2|", "mail|a letter|"], says(n)


def test_when_it_is_quiet(n):
    bell = lambda: n.pixels(*[int(v) for v in n.raw["module-notifications"]][:2], 30, 28)
    n.state()
    before = bell()
    do(n, "quiet_apps", "chat, steam")
    send(n, "-a", "Chatty", "psst"), send(n, "-a", "mail", "a letter")
    comes(n, "a letter")
    assert len(says(n)) == 1, says(n)
    n.msg("do", "notes", "clear"), n.until(lambda: not cards(n), "an empty screen")
    do(n, "quiet_hours", "on")
    send(n, "at night"), send(n, "-u", "critical", "Fire")
    comes(n, "Fire")
    assert len(says(n)) == 1, says(n)
    n.msg("do", "notes", "clear"), do(n, "quiet_hours", "off")
    do(n, "quiet_fullscreen", "on")
    n.app("a game"), n.msg("do", "fullscreen")
    n.until(lambda: "fullscreen" in n.window("a game").flags, "fullscreen")
    send(n, "not now")
    time.sleep(.5)
    assert not says(n), says(n)
    n.msg("do", "fullscreen"), time.sleep(.3)
    send(n, "now"), comes(n, "now")


def test_keys_and_scripts(n):
    conf = n.dir / "home/.config/runewm/config"
    conf.write_text(NEW + f'on = notification echo "$RUNEWM_APP: $RUNEWM_TITLE" >> {n.dir}/heard\n')
    time.sleep(.5)
    for name in "one", "two", "three":
        send(n, "-a", "app", name, "text")
    comes(n, "three")
    n.msg("do", "notes", "dismiss")
    n.until(lambda: len(says(n)) == 2 and "two" in says(n)[-1], "the newest to go")
    n.msg("do", "notes", "clear")
    n.until(lambda: not says(n), "all to go")
    n.msg("do", "notes", "list")
    n.until(lambda: any("Do not disturb" in t for *_, t in n.menu()), "the list")
    heard = (n.dir / "heard").read_text().splitlines()
    assert heard == ["app: one", "app: two", "app: three"], heard
    # what a message says is never run
    send(n, "$(touch " + str(n.dir / "oops") + ")", "`touch " + str(n.dir / "oops") + "`")
    time.sleep(.5)
    assert not (n.dir / "oops").exists()


def test_warnings_can_end(n):
    send(n, "-u", "critical", "Fire")
    comes(n, "Fire"), time.sleep(1.5)
    assert says(n), "it stays until somebody clicks it"
    do(n, "notes_own_time", "off"), do(n, "notes_time", "1")
    send(n, "-t", "60000", "an ad that wants a minute")
    comes(n, "an ad")
    n.until(lambda: not any("an ad" in s for s in says(n)), "it to go after a second", 3)


def test_nobody_answers_for_the_user(n):
    """a message must not answer the question about the screen, and must not take a warning away"""
    do(n, "notes_most", "1"), n.msg("do", "settings")
    n.until(lambda: n.msg("get", "scale"), "the settings")
    # the question only comes for what was changed in the settings themselves
    for c in "scale":
        n.keys(c)
    n.still(), n.keys("right"), n.keys("esc"), n.keys("esc")
    comes(n, "Keep the screen like this?")
    scale = n.msg("get", "scale")
    send(n, "psst"), time.sleep(.5)
    assert any("Keep the screen" in s for s in says(n)) and n.msg("get", "scale") == scale, (says(n), scale, n.msg("get", "scale"))


def test_warnings_are_not_replaced(n):
    do(n, "notes_group", "on")
    send(n, "-a", "disk", "-u", "critical", "It is full"), send(n, "-a", "disk", "by the way")
    comes(n, "by the way")
    assert any("It is full" in s for s in says(n)), says(n)
    # a newer warning takes the place of the old one
    send(n, "-a", "disk", "-u", "critical", "It burns"), comes(n, "It burns")
    assert not any("It is full" in s for s in says(n)), says(n)


for test in [test_every_card, test_picture_is_there, test_it_waits_for_the_reader, test_how_many, test_when_it_is_quiet, test_keys_and_scripts, test_warnings_can_end, test_nobody_answers_for_the_user, test_warnings_are_not_replaced]:
    test.nest = dict(config=NEW)
