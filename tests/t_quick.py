"""The quick display after a key for the volume or the light, and the settings for screenshots."""
import subprocess
import time

from t_overview import NEW, do

WPCTL = r'''#!/bin/sh
echo "wpctl $*" >> "@/stubs"
at="@/volume"; [ -e $at ] || echo "55 " > $at
read now muted < $at
case "$1" in
status) printf 'Audio\n ├─ Sinks:\n │  *   53. Built-in Audio  [vol: %s%s]\n ├─ Sources:\n │  *   54. Built-in Mic  [vol: 0.40]\n' "$(awk "BEGIN{print $now/100}")" "${muted:+ MUTED}";;
set-volume) most=$(awk "BEGIN{print $3*100}"); by=${5%%%*}; case $5 in *-) now=$((now - by));; *) now=$((now + by));; esac
    [ $now -gt $most ] && now=$most; [ $now -lt 0 ] && now=0; echo "$now $muted" > $at;;
set-mute) case "$2" in *SINK*) [ "$muted" ] && muted= || muted=yes; echo "$now $muted" > $at;; esac;;
esac
'''


def before(n):
    (n.dir / "bin/wpctl").write_text(WPCTL.replace("@", str(n.dir)))


def quick(n):
    """the words of the display and where it is, if there is one"""
    line = next((l.split() for l in n.msg("state").splitlines() if l.startswith("quick ")), None)
    return (" ".join(line[5:]), tuple(map(int, line[1:5]))) if line else None


def loud(n):
    n.until(lambda: "module-volume" in n.msg("state"), "the speakers to be known")


def shows(n, words):
    """in the next picture, which may take a moment on a busy computer"""
    n.until(lambda: (quick(n) or [None])[0] == words, f"{words}, there is {quick(n)}")


def test_quick(n):
    loud(n), n.still()
    # the bar says it already
    n.keys("volumeup"), n.still()
    assert not quick(n)
    # but not when it is hidden
    do(n, "set bar off"), n.still()
    n.keys("volumeup"), time.sleep(.3)
    words, (x, y, w, h) = quick(n)
    assert words == "65%" and abs(x + w // 2 - 960) <= 1 and 900 < y < 1040, quick(n)
    # it says at once what will be, and what is stays in the end
    for _ in range(3):
        n.keys("volumeup")
    shows(n, "80%")
    n.keys("mute"), n.until(lambda: quick(n)[0] == "muted", "it to say so")
    n.keys("mute"), time.sleep(.5)
    shows(n, "80%"); assert (n.dir / "volume").read_text().split() == ["80"]
    # with the settings open, too, and they stay
    n.keys("super", "comma"), n.until(lambda: n.menu(), "the settings")
    n.keys("volumeup"), n.until(lambda: (n.dir / "volume").read_text().split() == ["85"], "it to be louder behind the settings")
    n.keys("volumedown"), n.until(lambda: (n.dir / "volume").read_text().split() == ["80"], "and back")
    assert n.menu(), "the settings are still there"
    n.keys("esc"), n.until(lambda: not n.menu(), "them to close")
    # each key starts the time again, and then it goes
    for _ in range(4):
        time.sleep(.6)
        n.keys("volumedown")
        assert quick(n)
    n.until(lambda: not quick(n), "it to go", 4)
    # the loudest there may be
    do(n, "set volume_most 70")
    for _ in range(5):
        n.keys("volumeup")
    shows(n, "70%")
    # another thing takes its place, and the light has one too
    n.keys("brightnessdown")
    shows(n, "95%"); assert n.msg("get", "brightness").strip() == "95", (quick(n), n.msg("get", "brightness"))
    do(n, "set quick off"), n.until(lambda: not quick(n), "it to go", 4)
    n.keys("volumedown")
    assert not quick(n)


def test_quick_looks(n):
    loud(n), do(n, "set quick on"), do(n, "set quick_for volume mic brightness language caps workspace")
    # everything fits everywhere, and nothing jumps when it is muted
    for frame in "round", "retro":
        do(n, "set frame", frame)
        for style in "blocks", "line", "runes", "number":
            do(n, "set quick_style", style)
            for at in "bottom", "top", "middle", "left", "right":
                do(n, "set quick_at", at)
                for length in 6, 60:
                    do(n, "set quick_length", str(length)), n.keys("volumeup"), n.still()
                    before = quick(n)[1]
                    n.keys("mute"), n.still()
                    x, y, w, h = after = quick(n)[1]
                    assert before == after and x >= 0 and y >= 0 and x + w <= 1920 and y + h <= 1080, (style, at, length, before, after)
                    n.keys("mute")
    n.keys("capslock"), n.still()
    shows(n, "Caps Lock on")
    n.keys("capslock"), n.still()
    shows(n, "Caps Lock off")
    do(n, "workspace 3"), n.still()
    shows(n, "Workspace 3")
    for bad in "set quick_letters a", "set quick_for volume smell", "set quick_time 0":
        do(n, bad)
    assert n.msg("get", "quick_letters").strip() == "█░"
    # in the way of nobody: a click goes through it
    n.app("a", "--color", "#804040"), n.still(), do(n, "set quick_at middle"), n.keys("volumeup"), n.still()
    x, y, w, h = quick(n)[1]
    n.click(x + w // 2, y + h // 2)
    n.until(lambda: "pressed" in str(n.heard("a")), "the window behind it to be clicked")


def test_shots(n):
    grim = n.dir / "bin/grim"
    grim.write_text('#!/bin/sh\nfor f in "$@"; do :; done\necho "grim $*" >> "%s/stubs"; echo picture > "$f"\n' % n.dir)
    grim.chmod(0o755)
    stubs = lambda: (n.dir / "stubs").read_text() if (n.dir / "stubs").exists() else ""
    folder = n.dir / "home/my 'shots'"
    do(n, "set shots_folder ~/my 'shots'"), do(n, "set shots_name shot"), do(n, "set shots_copy off"), do(n, "set shots_pointer on")
    # a word that means something else for `do`
    (n.dir / "bin/draw").write_text('#!/bin/sh\necho then >> "$HOME/then"\ncat "$1" > /dev/null\n'), (n.dir / "bin/draw").chmod(0o755), do(n, "set shots_then draw")
    for count in 1, 2, 3:
        do(n, "screenshot screen")
        n.until(lambda: folder.exists() and len(list(folder.glob("*.png"))) == count, f"picture {count}")
    assert sorted(f.name for f in folder.glob("*")) == ["shot.png", "shot_2.png", "shot_3.png"]
    n.until(lambda: (n.dir / "home/then").exists() and (n.dir / "home/then").read_text().count("then") == 3, "the program after it")
    assert "grim -c" in stubs() and "wl-copy" not in stubs() and "notify-send -a Screenshot Saved " in stubs(), stubs()
    # nothing is kept, only copied
    do(n, "set shots_save off"), do(n, "set shots_then"), do(n, "set shots_note off"), do(n, "set shots_delay 1")
    now = time.time()
    do(n, "screenshot screen")
    n.until(lambda: stubs().count("grim") == 4, "the last picture")
    assert time.time() - now >= .9 and len(list(folder.glob("*"))) == 3
    n.until(lambda: not list(n.dir.rglob("runewm-shots/*")), "nothing to be left of it")


test_quick.nest = test_quick_looks.nest = dict(config=NEW + "bar_right = volume settings\nrepeat_delay = 1000\n", before=before)
test_shots.nest = dict(config=NEW)


def test_window_list_after_a_workspace(n):
    """The window in front is the first of the list, also when it is in front because the workspace was changed."""
    n.app("notes", "--color", "#804040"), n.app("film", "--color", "#408040")
    do(n, "workspace 2")
    n.app("chat", "--color", "#404080")
    do(n, "workspace 1"), n.settle()
    front = lambda: next((w.title for w in n.state() if w.id == n.focus), None)
    assert front() == "film"
    # one Alt+Tab goes to the one before, which is the chat
    n.keys("alt", "tab"), n.settle()
    n.until(lambda: front() == "chat", "the window used before this one")
    n.keys("alt", "tab"), n.settle()
    n.until(lambda: front() == "film", "and back again")
