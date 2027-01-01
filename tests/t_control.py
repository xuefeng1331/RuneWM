"""The control center: tiles, sliders, the music, notifications and buttons in one menu."""
import subprocess
import time

from nest import fakes
from t_bar import WPCTL, config, stubs
from t_overview import NEW, do

RIGHT = 0x111
ALL = fakes("net", "blue", "player", "power")


def loud(n):
    (n.dir / "bin/wpctl").write_text(WPCTL.format(dir=n.dir))
    ALL(n)


def lines(n):
    return [t for *_, t in n.menu()]


def kind(n):
    return next((l.split()[1] for l in n.msg("state").splitlines() if l.startswith("menu ")), None)


def spot(n, name):
    """the middle of a tile, a slider or a button"""
    found = []
    n.until(lambda: found.append(next(((x, y) for x, y, t in n.menu() if t[2:].startswith(name)), None)) or found[-1], f"{name} in {lines(n)}")
    return found[-1]


def says(n, text):
    n.until(lambda: any(t[2:] == text for t in lines(n)), f"{text!r}, there is {lines(n)}")


def opened(n):
    if kind(n) != "Drop(Control)":
        do(n, "control")
    n.until(lambda: kind(n) == "Drop(Control)", "the control center"), n.still()


def get(n, key):
    return n.msg("get", key).strip()


def test_tiles(n):
    # the key, the button in the bar, and both again to close it
    n.keys("super", "a"), n.until(lambda: kind(n) == "Drop(Control)", "the key to open it")
    n.keys("super", "a"), n.until(lambda: kind(n) is None, "the key to close it")
    n.click(*n.bar("control")), n.until(lambda: kind(n) == "Drop(Control)", "the button to open it")
    says(n, "Wi-Fi not connected [on]"), says(n, "Power mode Balanced"), n.still()
    # a press switches, and it stays open
    for name, key, on, off in ("Do not disturb", "quiet", "on", "off"), ("Snow", "snow", "on", "off"), ("Night light", "night", "on", "off"), ("Window mode", "window_mode", "free", "tiles"):
        for want in on, off:
            n.click(*spot(n, name)), n.until(lambda: get(n, key) == want, f"{key} {want}")
            says(n, f"{name} {want}" + ("" if key == "window_mode" else f" [{want}]"))
    n.click(*spot(n, "Wi-Fi")), n.until(lambda: any("WirelessEnabled 0" in a for a in n.asked()), f"no Wi-Fi, {n.asked()}")
    n.click(*spot(n, "Bluetooth")), says(n, "Bluetooth on [on]")
    assert kind(n) == "Drop(Control)"
    # what isn't on this computer isn't there
    assert not any("Sound" in t or "Volume" in t or "Brightness" in t for t in lines(n))
    n.keys("esc"), n.until(lambda: kind(n) is None, "it to close")


def test_keys(n):
    opened(n), says(n, "Wi-Fi not connected [on]"), says(n, "Power mode Balanced"), n.still()
    marked = lambda: next(t[2:] for t in lines(n) if t.startswith("*"))
    assert marked().startswith("Wi-Fi"), marked()
    for key, there in ("right", "Bluetooth"), ("down", "Night light"), ("left", "Do not disturb"), ("up", "Wi-Fi"), ("up", "Settings"), ("right", "Lock"), ("down", "Wi-Fi"):
        n.keys(key)
        assert marked().startswith(there), (key, there, marked())
    n.keys("down"), n.keys("space"), says(n, "Do not disturb on [on]")
    n.keys("enter"), says(n, "Do not disturb off [off]")
    # all of them can be reached
    seen = set()
    for _ in range(20):
        n.keys("tab"), seen.add(marked().split(" ")[0])
    assert seen >= {"Wi-Fi", "Bluetooth", "Stay", "Power", "Previous", "Pause", "Next", "Settings", "Lock"}, seen


def test_further_in(n):
    """a tile leads to the whole menu, and from there back to the same tile"""
    opened(n), says(n, "Wi-Fi not connected [on]"), n.still()
    n.keys("shift", "enter"), n.until(lambda: kind(n) == "Drop(Network)", "the networks"), says(n, "Home saved")
    assert not lines(n)[-1].startswith("*") and lines(n)[-1][2:] == "Control center back", lines(n)
    n.keys("esc"), n.until(lambda: kind(n) == "Drop(Control)", "back again")
    assert any(t.startswith("* Wi-Fi") for t in lines(n)), lines(n)
    # the other button, and the end of a tile
    n.click(*spot(n, "Bluetooth"), RIGHT), n.until(lambda: kind(n) == "Drop(Bluetooth)", "Bluetooth")
    n.click(*spot(n, "Control center")), n.until(lambda: kind(n) == "Drop(Control)", "back again")
    assert any(t.startswith("* Bluetooth") for t in lines(n)), lines(n)
    x, y = spot(n, "Do not disturb")
    n.click(x + 100, y), n.until(lambda: kind(n) == "Drop(Notifications)", "the notifications")
    assert get(n, "quiet") == "off"
    # another part of the bar is another menu, and Escape closes that one
    n.click(*n.bar("clock")), n.until(lambda: kind(n) == "Drop(Clock)", "the calendar")
    n.keys("esc"), n.until(lambda: kind(n) is None, "it to close")
    # from the settings nothing leads back
    opened(n), n.keys("shift", "enter"), n.until(lambda: kind(n) == "Drop(Network)", "the networks")
    do(n, "settings"), n.until(lambda: kind(n) == "Settings", "the settings")
    n.keys("esc"), n.until(lambda: kind(n) is None, "them to close")


def test_sliders(n):
    opened(n), says(n, "Sound 70% [on]")
    slider = lambda: next((x, y, t) for x, y, t in n.menu() if t[2:].startswith("Volume "))
    x, y, text = slider()
    left, wide = map(int, text.split()[-2:])
    n.click(left + wide // 4, y)
    n.until(lambda: any(s.startswith("wpctl set-volume 53 2") for s in stubs(n)), f"it to get quiet, {stubs(n)[-5:]}")
    n.drag((left + 5, y), (left + wide - 2, y))
    n.until(lambda: any(s.startswith("wpctl set-volume 53 9") for s in stubs(n)), f"it to get loud, {stubs(n)[-5:]}")
    n.click(left - 60, y), n.until(lambda: "wpctl set-mute 53 toggle" in stubs(n), "it to be silent")
    assert any(t[2:].startswith("Microphone mute 30%") for t in lines(n)), lines(n)
    n.click(*spot(n, "Sound"), RIGHT), says(n, "HDMI"), n.until(lambda: any("Chromium" in t for t in lines(n)), "the apps")


def test_music_and_modes(n):
    opened(n), says(n, "Somebody First song")
    n.click(*spot(n, "Next")), n.until(lambda: "next" in n.asked(), f"the next song, {n.asked()}")
    n.click(*spot(n, "Power mode")), says(n, "Power mode Full speed")
    n.click(*spot(n, "Power mode")), says(n, "Power mode Save power")
    n.click(*spot(n, "Lock")), n.until(lambda: "gate" in n.msg("state"), "the lock")


def test_notifications(n):
    says_so = lambda i: subprocess.run(["/usr/bin/notify-send", "-t", "300", "-a", "Mail", f"Letter {i}", "Hello"], env=n.env, check=True)
    opened(n), says(n, "Notifications all quiet"), n.keys("esc")
    for i in range(5):
        says_so(i)
    n.until(lambda: "note" not in n.msg("state"), "all of them to go away", 10)
    opened(n)
    news = [t for t in lines(n) if "Letter" in t]
    assert len(news) == 3 and "Letter 4" in news[0], lines(n)
    n.click(*spot(n, "All 5 notifications")), n.until(lambda: kind(n) == "Drop(Notifications)", "all of them")
    assert sum("Letter" in t for t in lines(n)) == 5
    n.click(*spot(n, "Clear all")), n.keys("esc"), says(n, "Notifications all quiet")
    do(n, "set control_notes 0"), says(n, "Notifications all quiet")


def test_stay_awake(n):
    """nothing locks while it is on, and it does again when it is off"""
    opened(n), n.click(*spot(n, "Stay awake")), says(n, "Stay awake on [on]"), n.keys("esc")
    time.sleep(5)
    assert "gate" not in n.msg("state"), "it locked"
    do(n, "awake"), n.until(lambda: "gate" in n.msg("state"), "the lock", 8)


def test_hours_come_back(n):
    opened(n), says(n, "Night light 20:00-07:00 [on]")
    n.click(*spot(n, "Night light")), says(n, "Night light off [off]")
    n.click(*spot(n, "Night light")), says(n, "Night light 20:00-07:00 [on]")


def test_your_own(n):
    opened(n), says(n, "Fog off [off]"), says(n, "Touch it"), n.still()
    n.click(*spot(n, "Fog")), says(n, "Fog on [on]")
    assert get(n, "snow_over") == "on"
    n.click(*spot(n, "Touch it")), n.until((n.dir / "home/touched").exists, "the command"), n.until(lambda: kind(n) is None, "it to close")
    # the switches in the settings only take one out, or put it at the end
    do(n, "set tile_snow off"), n.until(lambda: get(n, "control_tiles") == "Fog Touch_it", "no snow")
    do(n, "set tile_color on"), n.until(lambda: get(n, "control_tiles") == "Fog Touch_it color", "a color")
    for key, bad in ("control_tiles", "nonsense"), ("control_shows", "tiles tiles"), ("control_shows", '""'), ("tile_color", "maybe"), ("control_sliders", "bass"):
        before = get(n, key)
        try:
            do(n, f"set {key} {bad}")
        except AssertionError:
            pass
        time.sleep(.2)
        assert get(n, key) == before, (key, bad)
    # nothing in it is no reason to fall over
    do(n, "set control_tiles"), opened(n), says(n, "Settings")


def test_everything_fits(n):
    """on a small screen, with all there is, at every place and in every style"""
    every = "network bluetooth quiet night awake mode snow windows sound mic saver animations language ime look wallpaper screenshot color overview clipboard screen settings lock power"
    do(n, f"set control_tiles {every}"), do(n, "set control_notes 10")
    for style in "letters", "filled", "plain":
        do(n, f"set control_style {style}")
        for place in "button", "middle", "left", "right", "top", "bottom":
            do(n, f"set control_at {place}"), opened(n)
            n.until(lambda: len(lines(n)) > 15, "the tiles"), n.still()
            x, y, w, h = map(int, next(l for l in n.msg("state").splitlines() if l.startswith("menu ")).split()[-4:])
            assert x >= 0 and y >= 0 and x + w <= 1280 and y + h <= 720, (style, place, x, y, w, h)
            assert all(x < mx < x + w and y < my < y + h for mx, my, _ in n.menu()[1:]), (style, place)
            n.keys("esc"), n.until(lambda: kind(n) is None, "it to close")
    # without its button it is in the corner
    do(n, "set part_control off"), do(n, "set control_at button"), opened(n), n.still()
    x, y, w, h = map(int, next(l for l in n.msg("state").splitlines() if l.startswith("menu ")).split()[-4:])
    assert x + w > 1260 and y < 60, (x, y, w, h)


def test_nothing_is_asked_before(n):
    """the services behind it are left alone until somebody wants to see them"""
    time.sleep(1)
    assert "Wi-Fi" not in n.msg("state") and n.asked() == ["ready"], n.asked()
    opened(n), says(n, "Wi-Fi not connected [on]"), says(n, "Power mode Balanced")


for name, test in list(globals().items()):
    if name.startswith("test_"):
        test.nest = dict(config=NEW, before=ALL)
test_sliders.nest = dict(config=NEW + "control_tiles = sound mic\n", before=loud)
test_stay_awake.nest = dict(config=NEW + "lock_after = 0.05\n")
test_hours_come_back.nest = dict(config=NEW + "night = 20:00-07:00\n")
test_your_own.nest = dict(config=NEW + "control_tiles = snow Fog Touch_it\ntile = Fog ᚠ set snow_over toggle\ntile = Touch_it ᛏ run touch touched\n")
test_everything_fits.nest = dict(config=NEW + "resolution = 1280x720\nclips = 20\nkeyboard = us,vn\n", before=loud)
test_nothing_is_asked_before.nest = dict(config=NEW + "bar_left = apps\nbar_center = clock\nbar_right = control\n", before=ALL)
