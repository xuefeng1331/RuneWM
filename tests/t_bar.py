"""The bar on every side, its parts, and their menus. The services behind them are played by fakes.py."""
import subprocess, time

from nest import KEYS, fakes

NEW = "start =\nwallpaper = stars\nsnow = off\nanimations = off\n"
FULL = ("bar_left = apps workspaces windows\nbar_center = clock\n"
        "bar_right = media cpu ram traffic disk tray ime volume mic network bluetooth notifications window_mode settings power\n")
ALL = fakes("net", "blue", "player", "ime", "tray")
RIGHT, MIDDLE = 0x111, 0x112

WPCTL = """#!/bin/sh
echo "wpctl $*" >> {dir}/stubs
[ "$1" = get-volume ] && echo "Volume: 0.55"
[ "$1" = status ] && cat <<X
Audio
 ├─ Sinks:
 │  *   53. Built-in Audio                      [vol: 0.70]
 │      60. HDMI                                [vol: 0.40]
 ├─ Sources:
 │  *   54. Built-in Mic                        [vol: 0.30 MUTED]
 └─ Streams:
        73. Chromium                            
             63. output_FR       > ALC897 Analog:playback_FR	[active]
        77. cava                                
             81. input_FL        < ALC897 Analog:monitor_FL	[active]

X
exit 0
"""


def config(n):
    return n.dir / "home/.config/runewm/config"


def stubs(n):
    path = n.dir / "stubs"
    return path.read_text().splitlines() if path.exists() else []


def parts(n):
    """name of a part of the bar: left, top, right, foot"""
    n.state()
    out = {}
    for name, value in n.raw.items():
        if name.startswith("module-"):
            x, y, w, h = map(int, value)
            out[name.removeprefix("module-")] = (x, y, x + w, y + h)
    return out


def has(n, part):
    n.until(lambda: part in parts(n), f"{part} in the bar")


def lines(n):
    return [text for *_, text in n.menu()]


def line(n, text):
    """clicks the line with this in it"""
    n.until(lambda: any(text in l for l in lines(n)), f"a line with {text!r}, there is {lines(n)}")
    x, y, _ = next(l for l in n.menu() if text in l[2])
    n.click(x, y)


def shows(n, text):
    n.until(lambda: any(text in l for l in lines(n)), f"{text!r} in the menu, there is {lines(n)}")


def asked(n, what):
    n.until(lambda: what in n.asked(), f"{what!r}, got {n.asked()}")


def apart(n):
    """no part covers another, and all are on the screen"""
    all = list(parts(n).items())
    wide, high = map(int, n.raw["screen"])
    for i, (a, r) in enumerate(all):
        assert r[0] >= 0 and r[1] >= 0 and r[2] <= wide and r[3] <= high, (a, r)
        for b, s in all[i + 1:]:
            assert r[2] <= s[0] or s[2] <= r[0] or r[3] <= s[1] or s[3] <= r[1], (a, r, b, s)


def test_every_place_and_style(n):
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    n.app("a"), n.app("a window with a long name")
    has(n, "tray"), has(n, "network"), has(n, "media")
    for place in "top", "bottom", "left", "right":
        for style in "pills", "island", "boxes", "solid", "slim":
            config(n).write_text(NEW + FULL + f"bar = {place}\nbar_style = {style}\n")
            n.until(lambda: [n.msg("get", k).strip() for k in ("bar", "bar_style")] == [place, style], "the new look")
            n.top = 0
            n.still()
            # everything is beside everything else, and the windows are beside the bar
            apart(n)
            bar, wins = parts(n), n.state()
            edge = {"top": max(r[3] for r in bar.values()), "bottom": min(r[1] for r in bar.values()),
                    "left": max(r[2] for r in bar.values()), "right": min(r[0] for r in bar.values())}[place]
            for w in wins:
                x, y, wide, high = w.area
                ok = {"top": y >= edge, "bottom": y + high <= edge, "left": x >= edge, "right": x + wide <= edge}[place]
                assert ok, (place, style, edge, w.area)
        # a menu opens beside the bar, and not over it
        n.click(*n.bar("clock"))
        x, y, wide, high = map(int, n.raw_line("menu")[-4:])
        assert {"top": y >= edge, "bottom": y + high <= edge, "left": x >= edge, "right": x + wide <= edge}[place], (place, edge, (x, y, wide, high))
        n.keys("esc")


def test_small_screen(n):
    """what doesn't fit gets smaller, and nothing is on top of anything else"""
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    has(n, "tray"), has(n, "network"), has(n, "media")
    for i in range(6):
        n.app(f"window number {i}")
    for scale in "1.5", "2":
        config(n).write_text(NEW + FULL + f"scale = {scale}\n")
        n.until(lambda: n.raw_line("scale")[-1] == scale, "the scale")
        n.still()
        apart(n)


def test_places_of_parts(n):
    """each part can be put somewhere in the settings"""
    assert "disk" not in parts(n)
    n.msg("do", "set part_disk left")
    has(n, "disk")
    assert n.msg("get", "part_disk").strip() == "left" and "bar_left = apps workspaces title disk" in config(n).read_text().splitlines() or "part_disk = left" in config(n).read_text(), config(n).read_text()
    n.msg("do", "set part_disk off")
    n.until(lambda: "disk" not in parts(n), "the disk to go")
    n.msg("do", "set part_clock right")
    n.until(lambda: parts(n)["clock"][0] > 960, "the clock on the right")


def test_own_part_wins(n):
    """a part of the user's own that has the name of a newer one of ours"""
    has(n, "own0")
    assert "disk" not in parts(n)


def test_hiding(n):
    n.top = 0
    n.app("a")
    n.settle()
    n.go(900, 500)
    # the window has the whole screen
    n.until(lambda: n.window("a").area[1] == 0, "the whole screen")
    at = n.bar("apps")
    # nothing of it can be clicked now
    n.click(at[0], 12)
    assert not any("> " in l for l in lines(n)), lines(n)
    n.go(900, 500), n.go(900, 0)
    time.sleep(.1)
    n.click(*at)
    n.until(lambda: any(l.startswith(">") for l in lines(n)), "the apps")
    n.keys("esc")
    n.go(900, 500)
    time.sleep(.1)
    n.click(at[0], 12)
    assert not lines(n), lines(n)


def test_windows_in_the_bar(n):
    n.app("one"), n.app("two")
    has(n, "windows")
    one, two = n.window("one").id, n.window("two").id
    focused = lambda: int(n.raw_line("focus")[1])
    n.click(*n.bar(f"window{one}"))
    n.until(lambda: focused() == one, "one")
    # a second click puts it away, and a third brings it back
    n.click(*n.bar(f"window{one}"))
    n.until(lambda: focused() == two, "two")
    n.click(*n.bar(f"window{one}"))
    n.until(lambda: focused() == one, "one again")
    n.click(*n.bar(f"window{two}"), MIDDLE)
    n.until(lambda: len(n.state()) == 1, "two to close")
    n.click(*n.bar("windowmode"))
    n.until(lambda: n.msg("get", "window_mode").strip() == "free", "free windows")
    n.click(*n.bar("windowmode"))
    n.until(lambda: n.msg("get", "window_mode").strip() == "tiles", "tiles")


def test_sound(n):
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    has(n, "volume"), has(n, "mic")
    n.click(*n.bar("volume"))
    shows(n, "Chromium 55%")
    all = lines(n)
    assert [l for l in all if l.startswith("#")] == ["# Speakers", "# Microphone", "# Apps that play", "# Apps that listen"], all
    # pulled from end to end: the last one counts, and not every step is a program
    x, y, text = next(l for l in n.menu() if "Chromium" in l[2])
    left, wide = map(int, text.split()[-2:])
    n.drag((left + 5, y), (left + wide - 2, y))
    n.until(lambda: any(s.startswith("wpctl set-volume 73 9") for s in stubs(n)), f"the app louder, {stubs(n)[-5:]}")
    n.click(left - 60, y)
    n.until(lambda: "wpctl set-mute 73 toggle" in stubs(n), "the app silent")
    line(n, "HDMI")
    n.until(lambda: "wpctl set-default 60" in stubs(n), "the other speakers")
    line(n, "Sound settings")
    n.until(lambda: any("Microphone volume" in l for l in lines(n)), "the page about sound")
    n.keys("esc")
    n.click(*n.bar("volume"), RIGHT)
    n.until(lambda: "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle" in stubs(n), "mute")
    n.click(*n.bar("mic"), RIGHT)
    n.until(lambda: "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle" in stubs(n), "mute the microphone")


def test_network(n):
    has(n, "network")
    n.click(*n.bar("network"))
    asked(n, "scan")
    shows(n, "Home saved")
    all = lines(n)
    # the nameless one isn't there, and the one with two access points only once
    assert sum("Home" in l for l in all) == 1 and [w for l in all for w in ("Cafe Rune locked", "Office locked", "Free open", "Cable eth0 not connected") if w in l].__len__() == 4, all
    order = [l.split()[1] for l in all if any(w in l for w in ("Home", "Cafe", "Office", "Free"))]
    line(n, "Home")
    asked(n, "activate /org/freedesktop/NetworkManager/Settings/0 /org/freedesktop/NetworkManager/AccessPoint/0")
    shows(n, "Home connected")
    # a locked one asks; what is typed can't be read
    line(n, "Cafe")
    shows(n, "Password")
    for c in "abc":
        n.keys(c)
    shows(n, "Password •••")
    n.keys("enter")
    n.until(lambda: "too short" in n.msg("state"), "a word about it")
    for c in "defgh":
        n.keys(c)
    n.keys("enter")
    asked(n, "add Cafe Rune abcdefgh")
    n.until(lambda: "Is the password right?" in n.msg("state"), "the bad news", 12)
    # nothing of the wrong one stays
    asked(n, "delete Cafe Rune")
    line(n, "Cafe Rune locked")
    for c in "correct horse":
        n.keys("space" if c == " " else c)
    n.keys("enter")
    asked(n, "add Cafe Rune correct horse")
    shows(n, "Cafe Rune connected")
    # and all that time every line stayed where it was
    assert [l.split()[1] for l in lines(n) if any(w in l for w in ("Home", "Cafe", "Office", "Free"))] == order, (order, lines(n))
    line(n, "Work tunnel")
    shows(n, "Work tunnel on")
    line(n, "Work tunnel")
    asked(n, "deactivate /org/freedesktop/NetworkManager/ActiveConnection/vpn")
    line(n, "Cafe Rune")
    asked(n, "disconnect")
    line(n, "Forget a network"), shows(n, "Forget Home"), time.sleep(.5)
    # the line below comes up, and is safe from the second half of a double click
    x, y, _ = next(l for l in n.menu() if "Forget Home" in l[2])
    n.click(x, y), n.until(lambda: not any("Forget Home" in l for l in lines(n)), "it to leave the list"), n.click(x, y)
    assert next(l for l in n.menu() if l[1] == y)[2].endswith("Forget Cafe Rune"), n.menu()
    time.sleep(.5)
    assert n.asked().count("delete Home") == 1 and n.asked().count("delete Cafe Rune") == 1, n.asked()
    line(n, "Forget Cafe Rune")
    n.until(lambda: n.asked().count("delete Cafe Rune") == 2, "it to be forgotten")
    # the lines below it move up
    n.until(lambda: not any("Forget Cafe Rune" in l for l in lines(n)), "it to leave the list")
    line(n, "Back")
    line(n, "Wi-Fi")
    asked(n, "set /org/freedesktop/NetworkManager WirelessEnabled 0")
    # one that needs a name, too, is for the full program
    line(n, "Office")
    n.until(lambda: any("nm-connection-editor" in s for s in stubs(n)), "the full program")


def test_bluetooth(n):
    has(n, "bluetooth")
    n.click(*n.bar("bluetooth"))
    line(n, "Bluetooth off")
    asked(n, "set /org/bluez/hci0 Powered 1"), asked(n, "find")
    line(n, "Headset")
    asked(n, "connect Headset")
    shows(n, "Headset connected 80%")
    # no is a no, and nothing to complain about
    line(n, "Keyboard")
    shows(n, "Does Keyboard show 004711?")
    line(n, "- No")
    asked(n, "not paired")
    n.until(lambda: not any("004711" in l for l in lines(n)), "the question to go")
    assert "rejected" not in n.msg("state")
    line(n, "Keyboard")
    line(n, "Yes, it's the same")
    asked(n, "paired"), asked(n, "connect Keyboard")
    line(n, "Forget a device"), shows(n, "Forget Keyboard"), time.sleep(.5)
    line(n, "Forget Keyboard")
    asked(n, "remove /org/bluez/hci0/dev_2")
    # closing the menu ends the search, and a question nobody answers is a no
    n.keys("esc")
    asked(n, "stop finding")


def test_music_and_letters(n):
    has(n, "media"), has(n, "ime")
    n.click(*n.bar("media"))
    shows(n, "First song"), shows(n, "Somebody")
    line(n, "Next")
    shows(n, "Second song")
    n.click(*n.bar("media"), RIGHT)
    n.keys("esc")
    n.click(*n.bar("media"), RIGHT)
    asked(n, "playpause")
    n.click(*n.bar("ime"))
    assert "* Keyboard - English in use" in lines(n), lines(n)
    line(n, "Unikey")
    asked(n, "use unikey")
    # its own icon would be a second button for the same thing
    icons = lambda: sum(k.startswith("bar-tray") for k in (n.state(), n.raw)[1])
    has(n, "tray"), time.sleep(.3)
    assert icons() == 2, n.raw
    n.msg("do", "set part_ime off")
    n.until(lambda: icons() == 3, "it to come back once ours is gone")
    n.msg("do", "set part_ime right")
    n.until(lambda: icons() == 2, "one button again")
    n.click(*n.bar("ime"), RIGHT)
    asked(n, "toggle")
    # switched behind our back, as Ctrl+Space does: the sign follows once the key is up
    wide = lambda: parts(n)["ime"][2] - parts(n)["ime"][0]
    time.sleep(.3)
    before = wide()
    address = f"--address={n.env['DBUS_SESSION_BUS_ADDRESS']}"
    subprocess.run(["busctl", "--user", address, "call", "org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", "SetCurrentIM", "s", "wubi"], env=n.env, check=True)
    n.keys("ctrl")
    n.until(lambda: wide() > before, "the new sign")
    # and while Ctrl is still down, as soon as the other key is
    n.msg("key", KEYS["ctrl"], 1), time.sleep(.3)
    before = wide()
    subprocess.run(["busctl", "--user", address, "call", "org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", "SetCurrentIM", "s", "keyboard-us"], env=n.env, check=True)
    n.keys("space")
    n.until(lambda: wide() < before, "the sign to change with Ctrl down")
    n.msg("key", KEYS["ctrl"], 0)
    subprocess.run(["busctl", "--user", address, "call", "org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", "SetCurrentIM", "s", "wubi"], env=n.env, check=True)
    n.keys("ctrl")
    n.until(lambda: wide() == before, "it to go back")
    # the user's own word for it, and only an icon
    before = wide()
    n.msg("do", "set ime_names en EN, wubi five strokes")
    n.until(lambda: wide() > before, "the user's own words")
    n.msg("do", "set ime_shows icon")
    n.until(lambda: wide() < before, "only an icon")


def test_tray(n):
    has(n, "tray")
    n.until(lambda: sum(k.startswith("bar-tray") for k in (n.state(), n.raw)[1]) == 2, "both icons")
    first, second = [k.removeprefix("bar-") for k in n.raw if k.startswith("bar-tray")]
    n.click(*n.bar(first))
    n.until(lambda: any(a.startswith("clicked /StatusNotifierItem at") for a in n.asked()), "the click")
    n.click(*n.bar(first), MIDDLE)
    asked(n, "second /StatusNotifierItem")
    n.go(*n.bar(first)), n.msg("axis", -1)
    n.until(lambda: any(a.startswith("scrolled") for a in n.asked()), "the wheel")
    n.click(*n.bar(first), RIGHT)
    shows(n, "Open the window")
    all = lines(n)
    assert "- Sync off" in all and not any("Secret" in l for l in all) and "  Can't" in all, all
    line(n, "More")
    line(n, "Deep down")
    asked(n, "menu 7 clicked")
    n.until(lambda: not lines(n), "the menu to close")
    # one that knows no clicks shows its menu
    n.click(*n.bar(second))
    shows(n, "Open the window")
    line(n, "Sync")
    asked(n, "menu 3 clicked")
    n.click(*n.bar(first), RIGHT)
    shows(n, "Sync on")
    n.keys("esc")
    # an icon goes with its program
    subprocess.run(["pkill", "-f", str(n.fakes)])
    n.until(lambda: "tray" not in parts(n) and "network" not in parts(n) and "media" not in parts(n), "all of it to go")


def test_notifications(n):
    has(n, "notifications")
    send = lambda *what: subprocess.run(["/usr/bin/notify-send", *what], env=n.env, check=True)
    send("-a", "Mail", "-t", "1000", "A letter", "from somebody")
    n.until(lambda: "A letter" in n.msg("state"), "the card")
    n.until(lambda: "A letter" not in n.msg("state"), "it to go", 5)
    wide = parts(n)["notifications"]
    n.click(*n.bar("notifications"))
    shows(n, "A letter"), shows(n, "from somebody")
    # it was seen now, so the number is gone
    n.until(lambda: parts(n)["notifications"][2] - parts(n)["notifications"][0] < wide[2] - wide[0], "the number to go")
    line(n, "Do not disturb")
    n.until(lambda: n.msg("get", "quiet").strip() == "on", "quiet")
    send("Another one")
    shows(n, "Another one")
    assert "note" not in n.raw, "no card"
    line(n, "A letter")
    n.until(lambda: not any("A letter" in l for l in lines(n)), "it to go from the list")
    line(n, "Clear all")
    shows(n, "All quiet")


def test_lines_leave_one_by_one(n):
    """what is cleared goes line by line, and all of it can be used meanwhile"""
    has(n, "notifications")
    n.msg("do", "set quiet on")
    for i in range(5):
        subprocess.run(["/usr/bin/notify-send", "-a", "Mail", f"Letter {i}", "from somebody"], env=n.env, check=True)
    n.click(*n.bar("notifications"))
    shows(n, "Letter 4"), n.still()
    n.msg("do", "set animations on"), n.msg("do", "set menu_time 1000"), n.still()
    high = lambda: int(n.raw_line("menu-shown")[4])
    tall, before = high(), time.time()
    line(n, "Clear all")
    # the lines are gone for the mouse and the keyboard at once, and for the eye they go little by little
    assert not any("Letter" in l for l in lines(n)) and high() == tall, (lines(n), high(), tall)
    seen = {tall}
    while "moving true" in n.msg("state"):
        seen.add(high())
        assert time.time() - before < 5, "it never stands still"
    assert len(seen) > 5 and sorted(seen)[0] == high() < tall, seen
    # in the middle of it a new one may come, and the menu may close
    subprocess.run(["/usr/bin/notify-send", "-a", "Mail", "Letter 6"], env=n.env, check=True)
    shows(n, "Letter 6")
    line(n, "Clear all")
    subprocess.run(["/usr/bin/notify-send", "-a", "Mail", "Letter 7"], env=n.env, check=True)
    shows(n, "Letter 7")
    n.keys("esc")
    n.until(lambda: not n.menu(), "it to close")
    # every way there is works, and so does none
    for way in ["wipe", "slide", "off"]:
        n.msg("do", f"set menu_lines {way}")
        n.click(*n.bar("notifications"))
        n.still(), line(n, "Clear all")
        if way == "off":
            assert high() < tall and not any("Letter" in l for l in lines(n)), lines(n)
        n.keys("esc")
        subprocess.run(["/usr/bin/notify-send", "-a", "Mail", "Another letter"], env=n.env, check=True)


def test_calendar_and_system(n):
    import datetime
    today = datetime.date.today()
    has(n, "clock")
    n.click(*n.bar("clock"))
    all = lines(n)
    assert all[0] == today.strftime("%B %Y") and sum("today" in l for l in all) == 1, all
    line(n, "Next month")
    later = (today.replace(day=1) + datetime.timedelta(days=32))
    n.until(lambda: lines(n)[0] == later.strftime("%B %Y"), "the next month")
    line(n, "Today")
    n.until(lambda: lines(n)[0] == today.strftime("%B %Y"), "this month")
    n.keys("esc")
    n.click(*n.bar("system"))
    shows(n, "Memory"), shows(n, "Disk"), shows(n, "Running for")


def dressed(n, extra, look=NEW):
    config(n).write_text(look + FULL + extra.replace(";", "\n") + "\n")
    key, _, value = extra.split(";")[-1].partition(" = ")
    n.until(lambda: n.msg("get", key).strip().strip('"') == value, f"{key} to be {value}")
    n.still()


LOOKS = ["bar_length = 60;bar_align = start", "bar_length = 50;bar_margin = 10;bar_border = 3;bar_align = end", "bar_shows = icons;bar_icon_size = 28;tray_size = 30",
         "bar_shows = text;workspace_empty = hidden;bar_separator = ::", "bar_gap = 0;bar_radius = 40;workspace_size = 60", "bar_separator = ᛫;bar_gap = 12;bar_bold = on;apps_icon = MENU",
         "graph_style = letters;graph_length = 40;ram_shows = total", "bar_colors = #ffffff #000000;workspace_marker = dots;graph_style = line",
         "workspace_marker = line;cpu_shows = number;graph_style = dots", "part_icon = cpu none;part_color = clock #ff0000 #00ff00 #0000ff;part_icon = volume ABC;workspace_marker = frame"]


def test_looks_of_the_bar(n):
    """whatever it looks like, nothing is on top of anything else, on every side and in every style"""
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    n.app("a window with a long name")
    has(n, "tray"), has(n, "network"), has(n, "media")
    styles = ["pills", "island", "boxes", "solid", "slim"]
    for i, look in enumerate(LOOKS):
        for j, place in enumerate(["top", "bottom", "left", "right"]):
            dressed(n, f"bar = {place};bar_style = {styles[(i + j) % 5]};{look}")
            apart(n)
            assert len(parts(n)) > 8, (look, place, parts(n))


def test_short_bar(n):
    dressed(n, "bar_style = solid;bar_length = 50")
    wide = lambda: (min(r[0] for r in parts(n).values()), max(r[2] for r in parts(n).values()))
    assert 480 <= wide()[0] and wide()[1] <= 1440, wide()
    dressed(n, "bar_style = solid;bar_length = 50;bar_align = end")
    assert 960 <= wide()[0] and wide()[1] <= 1920, wide()
    # beside it, there is nothing to click on
    n.msg("do", "workspace 3"), n.click(300, 10)
    assert n.raw_line("workspace")[-1] == "3"


def test_tips(n):
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    n.app("a window with a really long name")
    has(n, "tray"), has(n, "volume")
    tip = lambda: " ".join(n.raw["tip"][4:]) if n.state() is not None and "tip" in n.raw else ""
    n.go(*n.bar("volume"))
    assert tip() == "", "not at once"
    n.until(lambda: tip() == "Sound 70%", "the tip")
    # the next one doesn't wait, and it is on the screen
    n.go(*n.bar("power"))
    n.until(lambda: tip() == "Power", "the next tip", 0.4)
    x, y, w, h = map(int, n.raw["tip"][:4])
    assert x + w <= 1920 and y >= 36, (x, y, w, h)
    n.go(*n.bar("workspace0"))
    n.until(lambda: "a window with" in tip(), "the windows of a workspace")
    # a click is enough, and so is going away
    n.click(*n.bar("volume")), n.keys("esc")
    n.until(lambda: tip() == "", "no tip")
    n.go(*n.bar("power")), n.until(lambda: tip() == "Power", "the tip again"), n.go(900, 600)
    n.until(lambda: tip() == "", "no tip")
    n.msg("do", "set bar_tips off")
    n.go(*n.bar("power")), time.sleep(.7)
    assert tip() == ""


def test_own_clicks(n):
    """each button on each part can do something else"""
    dressed(n, "part_click = clock right workspace 4;part_click = clock up workspace 2;part_click = power left set gaps 20;bar_wheel = windows;graph_length = 15")
    here = lambda: n.raw_line("workspace")[-1]
    n.click(*n.bar("clock"), RIGHT)
    n.until(lambda: here() == "4", "workspace 4")
    n.click(*n.bar("power"))
    n.until(lambda: n.msg("get", "gaps").strip() == "20", "wider gaps")
    n.state()
    assert "menu" not in n.raw, "it doesn't do what it did before"
    n.go(*n.bar("clock")), n.msg("axis", "-15")
    n.until(lambda: here() == "2", "workspace 2")
    # the wheel somewhere else goes through the windows
    a, b = n.app("one"), n.app("two")
    n.until(lambda: n.top == n.win("two").id, "the new window")
    spot = lambda: n.go(*n.bar("settings"))
    spot(), n.msg("axis", "15")
    n.until(lambda: n.state() is not None and n.raw_line("focus")[-1] == str(n.win("one").id), "the other window")
    # wrong ones are told, and change nothing
    for bad in "part_click = clock nowhere quit", "part_click = clock left fly", "part_icon = nothing X", "part_color = cpu blue":
        config(n).write_text(NEW + FULL + bad + "\n")
        n.until(lambda: "Something in the settings is wrong" in n.msg("state"), bad)
        config(n).write_text(NEW + FULL)
        n.until(lambda: "Something in the settings is wrong" not in n.msg("state"), "it to be fine again")


def test_menu_below_its_part(n):
    """processor and memory have the same menu, but each opens it at its own place"""
    # until all have come, they make room for each other
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    has(n, "tray"), has(n, "network"), has(n, "media"), has(n, "volume"), has(n, "bluetooth"), has(n, "ime")
    middle = lambda part: sum(parts(n)[part][::2]) // 2
    for part in "cpu", "ram", "disk":
        n.click(middle(part), 20), n.still()
        x = middle(part)
        left, _, wide, _ = map(int, n.raw_line("menu")[-4:])
        assert abs(left + wide / 2 - x) <= 2 or left + wide >= 1900, (part, x, left, wide)
        n.keys("esc"), n.still()


def test_tray_gets_dressed(n):
    """new settings reach the icons of programs at once: how big they are, and their colour"""
    has(n, "tray"), n.still()
    def rows():
        x, y, r, f = parts(n)["tray"]
        # the first one is red and green
        dots, w = n.pixels(x, y, 40, f - y), 40
        lit = [dots[i * w:(i + 1) * w] for i in range(f - y)]
        return sum(any(abs(p[0] - p[1]) > 100 for p in row) for row in lit)
    small = rows()
    assert small > 8, small
    n.msg("do", "set bar_height 48"), n.msg("do", "set tray_size 30"), n.still()
    n.until(lambda: rows() > small + 5, "bigger icons")
    n.msg("do", "set tray_theme on")
    n.until(lambda: rows() == 0, "no colours but those of the theme")


def test_right_click_on_the_bar(n):
    spots = parts(n)
    x = (spots["workspaces"][2] + spots["clock"][0]) // 2
    n.click(x, 10, RIGHT)
    n.until(lambda: n.state() is not None and "menu" in n.raw, "the settings")
    assert any(t.endswith("Place top") for *_, t in n.menu()), n.menu()
    # and on a part that has nothing else for it
    n.keys("esc"), n.click(*n.bar("clock"), RIGHT)
    n.until(lambda: any(t.endswith("Place top") for *_, t in n.menu()), "the settings of the bar")


for test in [test_every_place_and_style, test_small_screen, test_sound, test_network, test_bluetooth, test_music_and_letters, test_tray, test_notifications, test_lines_leave_one_by_one, test_looks_of_the_bar, test_tips, test_menu_below_its_part, test_tray_gets_dressed]:
    test.nest = dict(config=NEW + FULL, before=ALL)
test_calendar_and_system.nest = dict(config=NEW)
test_places_of_parts.nest = dict(config=NEW)
test_own_part_wins.nest = dict(config=NEW + "bar_right = disk clock\nmodule = disk 60 echo mine\n")
test_hiding.nest = dict(config=NEW + "bar_hide = on\n")
test_windows_in_the_bar.nest = dict(config=NEW + FULL)
test_short_bar.nest = test_own_clicks.nest = test_right_click_on_the_bar.nest = dict(config=NEW + FULL)


def test_room_on_the_bar(n):
    """the clock stays in the middle with room beside it, nothing is said twice, and small parts share a box"""
    spot = lambda what: (n.state(), tuple(map(int, n.raw[f"module-{what}"])) if f"module-{what}" in n.raw else None)[1]
    n.until(lambda: spot("media"), "the song")
    other = n.app("something else with a name that is a lot longer than anybody would like to read in a bar, and then some")
    n.still()
    clock = spot("clock")
    assert abs(clock[0] * 2 + clock[2] - 1920) <= 2, clock
    for what, room in ("title", clock[0] - sum(spot("title")[::2])), ("media", spot("media")[0] - sum(clock[::2])):
        assert room >= 1920 * .05, (what, room)
    long = spot("media")[2]
    # the title of the window says what plays
    n.app(f"(2) {SONG} - a film"), n.still()
    assert spot("media")[2] < 60 < long and spot("clock") == clock, (spot("media"), long)
    # side by side without a gap, and each is still a button of its own
    touch = lambda a, b: sum(spot(a)[::2]) == spot(b)[0]
    assert touch("notifications", "control") and touch("control", "settings") and not touch("ram", "notifications")
    n.click(*n.bar("control")), n.until(lambda: n.menu(), "its menu"), n.keys("esc"), n.until(lambda: not n.menu(), "it to go")
    n.msg("do", "set bar_join off"), n.still()
    assert not touch("notifications", "control")
    with config(n).open("a") as file:
        file.write("\nbar_join = on\npart_color = control #ffffff #ffffff #204060\n")
    n.until(lambda: n.msg("get", "part_color").strip(), "the new settings")
    n.until(lambda: not touch("notifications", "control"), "a box of its own for the one with a color behind it")


SONG = "A song with a name that is far too long for any bar there is"
test_room_on_the_bar.nest = dict(config="start =\nsnow = off\nanimations = off\nbar_style = boxes\nbar_right = media cpu ram notifications control settings\n",
                                 before=fakes("player"), env={"FAKE_SONG": SONG})


def test_wheel_on_the_bar(n):
    """it goes through the workspaces where the workspaces are, and nowhere else"""
    at = lambda: (n.state(), n.ws)[1]
    first = at()
    x, y, w, h = map(int, n.raw["module-workspaces"])
    for spot in n.bar("clock"), n.bar("settings"), (700, 20):
        n.go(*spot), n.msg("axis", "15")
        time.sleep(.1)
        assert at() == first, spot
    # on a number, and on the edge beside them
    n.go(*n.bar("workspace0")), n.msg("axis", "15"), n.until(lambda: at() == first + 1, "the next one")
    n.go(x + 2, y + h // 2), n.msg("axis", "15"), n.until(lambda: at() == first + 2, "the one after it")
    n.msg("axis", "-15"), n.until(lambda: at() == first + 1, "one back")
    # whoever wants it everywhere can have that
    n.msg("do", "set bar_wheel workspaces"), n.go(*n.bar("clock")), n.msg("axis", "-15"), n.until(lambda: at() == first, "the first one")


test_wheel_on_the_bar.nest = dict(config="start =\nsnow = off\nanimations = off\nbar_style = boxes\n")
