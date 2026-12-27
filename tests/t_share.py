"""Screen sharing the way OBS uses it: through the desktop portal and PipeWire."""

import json
import os
import re
import shutil
import subprocess
import time
from pathlib import Path

from nest import ROOT


def media(n):
    """a media server of our own, which knows of no sound card and no camera"""
    n.spawn(["pipewire"])
    n.until(lambda: (n.dir / "run/pipewire-0").exists(), "PipeWire")
    n.spawn(["wireplumber", "-p", "video-only"])
    # programs started by the tests go where the WM's programs go
    n.until(lambda: "bus " in n.msg("state"), "the bus")
    n.env["DBUS_SESSION_BUS_ADDRESS"] = re.search(r"^bus (\S+)$", n.msg("state"), re.M)[1]


def ask(n, name, kinds=3, cursor=1, token=None):
    n.spawn(["/usr/bin/python3", str(ROOT / "tests/sharer.py"), name, str(kinds), str(cursor), *([token] if token else [])], GDK_BACKEND="wayland")


def choose(n, text):
    row = n.until(lambda: next((r for r in n.menu() if text in r[2]), None), f"{text!r} on offer", 15)
    n.click(row[0], row[1])


def stop(n):
    """a click on the mark in the bar tells who sees it, and only its last line ends that"""
    n.until(lambda: "bar-sharing" in n.msg("state"), "the mark in the bar")
    n.click(*n.bar("sharing"))
    n.until(lambda: n.menu(), "the menu of the mark")
    n.settle()
    assert "bar-sharing" in n.msg("state"), "looking must not stop it"
    x, y, _ = next(row for row in n.menu() if "Stop" in row[2])
    n.click(x, y)


def frames(n, name):
    return [l.split()[1:] for l in n.heard(name) if l.startswith("frame ")]


def sees(n, name, what, size=None):
    def look():
        last = frames(n, name)[-1:]
        return last and what(*map(int, last[0][1].split(","))) and (not size or last[0][0] == size)
    n.until(look, f"{name} to see it, it saw {frames(n, name)[-3:]}")


BLUE = lambda r, g, b: abs(r - 0x20) < 6 and abs(g - 0x30) < 6 and abs(b - 0x40) < 6  # noqa: E731, kitty in the tests


def test_share_screen(n):
    media(n)
    n.kitty("blue")
    n.settle()
    ask(n, "obs")
    n.until(lambda: n.menu(), "the question", 15)
    assert "wants to see" in n.menu()[0][2], n.menu()
    choose(n, "The whole screen")
    n.hears("obs", "node 1920x1080 kind 1")
    sees(n, "obs", BLUE, "1920x1080")
    # what changes is seen
    n.keys("super", "2")
    n.still()
    sees(n, "obs", lambda *c: not BLUE(*c))
    n.keys("super", "1")
    sees(n, "obs", BLUE)
    # and next to nothing is sent while only the cursor blinks
    n.still()
    time.sleep(.3)
    before = len(frames(n, "obs"))
    time.sleep(1)
    assert len(frames(n, "obs")) - before <= 8, "it keeps sending the same picture"
    stop(n)
    n.hears("obs", "closed")
    n.until(lambda: "bar-sharing" not in n.msg("state"), "the mark to go")


test_share_screen.nest = {"beside": True}


def test_share_window(n):
    media(n)
    n.kitty("blue")
    blue = n.kids[-1]
    n.app("other")
    n.settle()
    ask(n, "call")
    choose(n, "blue")
    n.until(lambda: any(l.startswith("node ") for l in n.heard("call")), "the stream")
    size = lambda: "%dx%d" % tuple(n.win("blue").drawn)  # noqa: E731
    sees(n, "call", BLUE, size())
    # nothing moves in it, but whoever missed the first picture gets another one
    before = len(frames(n, "call"))
    n.until(lambda: len(frames(n, "call")) > before + 1, "more than one picture", 4)
    # another size, and another workspace: it stays in view
    n.click(*n.win("blue").middle)
    n.keys("super", "f")
    n.until(lambda: size() == "1920x1080", "fullscreen")
    sees(n, "call", BLUE, "1920x1080")
    n.keys("super", "2")
    n.still()
    sees(n, "call", BLUE, "1920x1080")
    # it is over when the window is
    blue.terminate()
    n.hears("call", "closed")


test_share_window.nest = {"beside": True}


def test_share_no_and_again(n):
    media(n)
    n.kitty("blue")
    n.settle()
    ask(n, "nosy")
    choose(n, "Don't share")
    n.hears("nosy", "refused 1")
    ask(n, "nosy2")
    n.until(lambda: n.menu(), "the question", 15)
    n.keys("esc")
    n.hears("nosy2", "refused 1")
    # an app that was allowed once is not asked about again
    ask(n, "obs")
    choose(n, "blue")
    n.until(lambda: any(l.startswith("token ") for l in n.heard("obs")), "a token")
    token = next(l.split()[1] for l in n.heard("obs") if l.startswith("token "))
    assert token != "none"
    stop(n)
    n.hears("obs", "closed")
    ask(n, "obs2", token=token)
    n.until(lambda: any(l.startswith("node ") for l in n.heard("obs2")), "the stream", 15)
    assert not n.menu()
    sees(n, "obs2", BLUE)


test_share_no_and_again.nest = {"beside": True}


def test_portal_screenshot(n):
    media(n)
    n.kitty("blue")
    n.settle()
    call = ["busctl", "--user", "call", "org.freedesktop.impl.portal.desktop.runewm", "/org/freedesktop/portal/desktop",
            "org.freedesktop.impl.portal.Screenshot", "Screenshot", "ossa{sv}", "/a/b", "", "", "0"]
    out = subprocess.run(call, env=n.env, capture_output=True, text=True, timeout=10).stdout
    assert out.startswith("ua{sv} 0 1 "), out
    file = re.search(r'"file://([^"]+)"', out)[1]
    size = subprocess.run(["magick", "identify", "-format", "%wx%h", file], capture_output=True, text=True).stdout
    assert size == "1920x1080", (file, size)


test_portal_screenshot.nest = {"beside": True}


def test_obs_records(n):
    """The real thing, if it is installed: OBS from Flatpak makes a film of the screen."""
    if not Path("/var/lib/flatpak/app/com.obsproject.Studio").exists():
        return print("OBS isn't installed")
    media(n)
    n.kitty("blue")
    n.settle()
    conf = n.dir / "home/.var/app/com.obsproject.Studio/config/obs-studio"
    (conf / "basic/profiles/Untitled").mkdir(parents=True)
    (conf / "basic/scenes").mkdir()
    ini = ("[General]\nFirstRun=true\nLastVersion=553648128\nEnableAutoUpdates=false\n"
           "[Basic]\nProfile=Untitled\nProfileDir=Untitled\nSceneCollection=Untitled\nSceneCollectionFile=Untitled\n")
    (conf / "global.ini").write_text(ini)
    (conf / "user.ini").write_text(ini)
    (conf / "basic/profiles/Untitled/basic.ini").write_text(
        f"[Output]\nMode=Simple\n[SimpleOutput]\nFilePath={conf}\nRecFormat2=mkv\nRecQuality=Stream\nStreamEncoder=x264\nRecEncoder=x264\n"
        "[Video]\nBaseCX=1920\nBaseCY=1080\nOutputCX=1920\nOutputCY=1080\nFPSCommon=60\n")
    scene = {"id": "scene", "name": "Scene", "settings": {"id_counter": 1, "items": [{"name": "Screen", "id": 1, "visible": True}]}}
    source = {"id": "pipewire-screen-capture-source", "versioned_id": "pipewire-screen-capture-source", "name": "Screen",
              "settings": {"ShowCursor": True}}
    (conf / "basic/scenes/Untitled.json").write_text(json.dumps(
        {"name": "Untitled", "current_scene": "Scene", "current_program_scene": "Scene", "scene_order": [{"name": "Scene"}], "sources": [scene, source]}))
    obs = n.spawn(["flatpak", "run", "com.obsproject.Studio", "--startrecording", "--disable-updater", "--disable-shutdown-check", "--multi"])
    choose(n, "The whole screen")
    film = n.until(lambda: next(conf.glob("*.mkv"), None), "the film", 20)
    # OBS itself is somewhere on top of it all: a workspace with only the blue window
    n.keys("super", "1")
    n.until(lambda: "bar-sharing" in n.msg("state"), "the mark in the bar")
    window = n.until(lambda: n.win("OBS"), "the window of OBS", 15)
    n.msg("do", "send 2") if window.ws == 1 else None
    n.keys("super", "1")
    n.still()
    # it is written in big pieces; the last ones can only show the blue window
    size = film.stat().st_size
    n.until(lambda: film.stat().st_size > size + 3_000_000, "more of the film", 30)
    obs.terminate()
    picture = n.dir / "film.png"
    subprocess.run(["ffmpeg", "-v", "fatal", "-i", film, "-update", "1", picture], check=True)
    if keep := os.environ.get("KEEP"):
        shutil.copy(picture, keep)
    out = subprocess.run(["magick", picture, "-crop", "1x1+960+700", "-depth", "8", "txt:-"], capture_output=True, text=True).stdout
    r, g, b = map(int, re.search(r"\((\d+),(\d+),(\d+)", out).groups())
    assert abs(r - 0x20) < 12 and abs(g - 0x30) < 12 and abs(b - 0x40) < 12, out


test_obs_records.nest = {"beside": True}
