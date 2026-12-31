"""Pockets with their settings, sounds, apps that ask to start at login, and settings that open where they were."""

import time

from nest import LEFT
from t_apps import bus_ready, notify
from t_look import by, config

NEW = "start =\nanimations = off\nsnow = off\n"
TERMINAL = "terminal = /usr/bin/kitty --config NONE -o confirm_os_window_close=0 --title term\n"


def write(n, more):
    before = n.log.read_text().count("new settings")
    config(n).write_text(NEW + more)
    n.until(lambda: n.log.read_text().count("new settings") > before, "the settings to be read")


def test_pocket_places(n):
    """Super and the key above Tab takes out a terminal, where the settings say."""
    write(n, TERMINAL)
    n.app("a"), n.settle()
    n.keys("super", "grave")
    w = n.wait_win("^term$")
    room = (192, 52)
    n.until(lambda: (n.win("^term$").w, n.win("^term$").h) == (134, 36), "it to have 70% of the room")
    w = n.win("^term$")
    assert "floating" in w.flags and n.focus == w.id and abs(w.x * 2 + w.w - room[0]) <= 1, w
    # it moves at once when that is changed
    for at, want in {"top": (19, 2, 153, 26), "bottom": (19, 28, 153, 26), "left": (0, 15, 153, 26), "right": (39, 15, 153, 26)}.items():
        write(n, TERMINAL + f"pocket_at = {at}\npocket_wide = 80\npocket_high = 50\n")
        n.until(lambda: (lambda w: (w.x, w.y, w.w, w.h))(n.win("^term$")) == want, f"it to be at the {at}: {want}")
    # a click beside it does nothing, unless the user wants that
    n.click(20, 1000)
    assert "visible" in n.win("^term$").flags and n.focus == n.win("^a$").id
    write(n, TERMINAL + "pocket_at = right\npocket_away = on\n")
    n.keys("super", "grave")
    x, y, w, h = n.win("^term$").content
    n.click(x + w / 2, y + h / 2)
    assert "visible" in n.win("^term$").flags and n.focus == n.win("^term$").id
    n.click(20, 1000)
    n.until(lambda: "visible" not in n.win("^term$").flags, "it to be put away")
    assert n.focus == n.win("^a$").id
    n.settle()
    n.keys("super", "grave")
    assert "visible" in n.win("^term$").flags
    n.keys("super", "grave")
    assert "visible" not in n.win("^term$").flags


def player(n):
    (n.dir / "bin/pw-play").write_text(f'#!/bin/sh\necho "$@" >> {n.dir}/played\n')
    (n.dir / "bin/pw-play").chmod(0o755)
    own = n.dir / "home/.local/share/sounds"
    own.mkdir(parents=True, exist_ok=True)
    (own / "my bell.wav").write_text("x"), (own / "it's.ogg").write_text("x"), (own / "notes.txt").write_text("x")


def played(n):
    path = n.dir / "played"
    return path.read_text().splitlines() if path.exists() else []


def test_sounds(n):
    bus_ready(n)
    notify(n, "chat", "hello", "there")
    n.keys("volumeup")
    time.sleep(.3)
    assert not played(n), "nothing makes a noise that nobody picked"
    # picking one lets the user hear it
    write(n, "sound_note = my bell\nsounds_loud = 30\n")
    n.until(lambda: len(played(n)) == 1, "the sound that was picked")
    assert played(n)[0].startswith("--volume=0.30 ") and played(n)[0].endswith("/my bell.wav"), played(n)
    notify(n, "chat", "hello", "again")
    n.until(lambda: len(played(n)) == 2, "a sound for a notification")
    time.sleep(.2)
    notify(n, "chat", "hello", "quietly", hints="{'suppress-sound': <true>}")
    # a warning has a sound of its own, and that is off
    notify(n, "chat", "help", "now", hints="{'urgency': <byte 2>}")
    # many at once are one
    [notify(n, "chat", "hello", str(i)) for i in range(2)]
    n.msg("do", "set quiet on")
    time.sleep(.2)
    count = len(played(n))
    assert count in (3, 4), played(n)
    notify(n, "chat", "hello", "nobody hears this")
    time.sleep(.3)
    assert len(played(n)) == count, played(n)
    write(n, "sound_volume = it's\n")
    n.until(lambda: len(played(n)) == count + 1, "the new sound")
    time.sleep(.2)
    n.keys("volumeup")
    n.until(lambda: len(played(n)) == count + 2, "a sound for the volume")
    assert played(n)[-1].endswith("/it's.ogg"), played(n)
    n.expected += ["settings:"]
    write(n, "sound_volume = no such thing\n")
    assert "there is no sound" in n.log.read_text()


test_sounds.nest = dict(config=NEW, before=player)


def asks(n):
    folder = n.dir / "home/.config/autostart"
    folder.mkdir(parents=True, exist_ok=True)
    for name, more in dict(chat="NoDisplay=true", off="Hidden=true", other="OnlyShowIn=GNOME;", never="X-GNOME-Autostart-enabled=false").items():
        (folder / f"{name}.desktop").write_text(f"[Desktop Entry]\nType=Application\nName={name}\nExec=touch {n.dir}/started-{name}\n{more}\n")


def test_apps_that_ask_to_start(n):
    there = lambda: sorted(p.name for p in n.dir.glob("started-*"))
    n.until(lambda: "started-chat" in there(), "the chat")
    time.sleep(.3)
    assert there() == ["started-chat"], there()


test_apps_that_ask_to_start.nest = dict(config="start =\nstart = true\n", before=asks)


def test_nobody_may_start(n):
    bus_ready(n), time.sleep(.5)
    assert not list(n.dir.glob("started-*"))


test_nobody_may_start.nest = dict(config="start =\nstart_apps = off\n", before=asks)


def test_settings_open_where_they_were(n):
    marked = lambda: [t for *_, t in n.menu()][1]
    page = lambda name: next((int(x) + 4, int(y) + 4) for _, x, y, t in (l.split(" ", 3) for l in n.msg("state").splitlines() if l.startswith("button")) if t == "page " + name)
    n.keys("super", "comma")
    n.click(*page("Dock"))
    first = marked()
    assert "Dock" in first, first
    n.keys("esc"), n.keys("super", "comma")
    assert "Dock" not in marked(), marked()
    n.msg("do", "set settings_page last")
    n.click(*page("Dock")), n.keys("esc")
    assert not n.menu()
    n.keys("super", "comma")
    assert marked() == first, marked()


for test in (test_pocket_places, test_settings_open_where_they_were):
    test.nest = dict(config=NEW)
