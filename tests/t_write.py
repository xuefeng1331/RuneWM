"""Writing Vietnamese and Chinese into our own fields, with the real Fcitx."""
import shutil
import subprocess
import time

from t_settings import mark, press, rows, saved, write

PROFILE = "[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM=bamboo\n\n" + "".join(
    f"[Groups/0/Items/{i}]\nName={name}\nLayout=\n\n" for i, name in enumerate(("keyboard-us", "bamboo", "pinyin"))) + "[GroupOrder]\n0=Default\n"
BASE = "start =\nanimations = off\nsnow = off\nwallpaper = plain\nrepeat_delay = 2000\n"


def fcitx(n):
    there = n.dir / "home/.config/fcitx5"
    there.mkdir(parents=True)
    (there / "profile").write_text(PROFILE)


words = lambda n: next((l for l in n.msg("state").splitlines() if l.startswith("words ")), "")


def start(n):
    n.fcitx = n.spawn(["/usr/bin/fcitx5", "--disable", "notificationitem,cloudpinyin"])
    bus = lambda *what: subprocess.run(["busctl", f"--address={n.env['DBUS_SESSION_BUS_ADDRESS']}", "--user", "call", "org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", *what],
                                       env=n.env, capture_output=True, text=True).stdout
    n.until(lambda: "bamboo" in bus("AvailableInputMethods"), "Fcitx", 10)
    n.use = lambda name: (bus("SetCurrentIM", "s", name), time.sleep(.1))


def test_vietnamese(n):
    start(n)
    n.msg("do", "settings account"), n.still()
    mark(n, "Nickname"), n.keys("enter"), n.still()
    # as it is: no input method is on
    write(n, "tees "), n.still()
    # every key goes to Fcitx and back first
    n.until(lambda: written(n) == "tees ", "the letters")
    n.keys("ctrl", "space"), n.still()
    write(n, "tieengs"), n.still()
    n.until(lambda: written(n) == "tees tiếng", "the word it is at", 3)
    write(n, " vieetj "), n.still()
    n.until(lambda: written(n) == "tees tiếng việt ", "both words")
    # back to letters, and what was written is saved
    n.keys("ctrl", "space"), write(n, "aa"), n.keys("enter"), n.still()
    assert "nickname = tees tiếng việt aa" in saved(n), saved(n)
    # the search looks while the word is still written
    n.keys("ctrl", "space"), write(n, "wall"), n.still()
    n.until(lambda: any("Wallpaper" in r for r in rows(n)), "what the search finds")
    # Esc, Backspace and the arrows do what they do everywhere
    n.keys("backspace"), n.keys("backspace"), n.keys("backspace"), n.keys("backspace"), n.still()
    n.until(lambda: written(n) == "", "an empty search")
    n.keys("esc"), n.still()
    n.until(lambda: not n.menu(), "the settings to close")


def test_chinese(n):
    start(n)
    n.msg("do", "settings account"), n.still()
    mark(n, "Nickname"), n.keys("enter"), n.still()
    write(n, "a"), n.until(lambda: written(n) == "a", "a letter")
    n.use("pinyin")
    write(n, "nihao")
    n.until(lambda: "你好" in words(n), "the suggestions", 5)
    assert written(n) == "ani hao", written(n)
    x, y, w, h = [int(v) for v in words(n).split()[1:5]]
    assert x >= 0 and y >= 0 and w > 100 and h > 20
    n.shot("/tmp/runewm-words.png")
    n.keys("space")
    n.until(lambda: written(n) == "a你好" and not words(n), "the word")
    # a click on a suggestion takes that one
    write(n, "hao")
    n.until(lambda: "好" in words(n), "more of them")
    first = words(n).split("|")[1]
    x, y, w, h = [int(v) for v in words(n).split()[1:5]]
    n.click(x + 20, y + h // 2)
    n.until(lambda: written(n) == "a你好" + first.split(". ")[1], "the one that was clicked")
    # a click somewhere else leaves the word as it is
    write(n, "ma")
    n.until(lambda: written(n).endswith("ma") and words(n), "a word that is not done")
    x, y = next(r for r in n.menu() if "Nickname" in r[2])[:2]
    press(n, "field"), n.still()
    assert written(n).endswith("ma") and not words(n), (written(n), words(n))
    n.keys("enter"), n.still()
    assert any(l.startswith("nickname = a你好") and l.endswith("ma") for l in saved(n)), saved(n)


def test_it_may_go(n):
    """Without Fcitx, or with one that hangs or dies, every key still works."""
    n.msg("do", "settings account"), n.still()
    mark(n, "Nickname"), n.keys("enter"), write(n, "one"), n.still()
    assert written(n) == "one", written(n)
    n.keys("esc"), n.keys("esc"), n.still()
    start(n)
    n.msg("do", "settings account"), n.still()
    mark(n, "Nickname"), n.keys("enter"), n.still()
    n.keys("ctrl", "space"), write(n, "ddi"), n.until(lambda: written(n) == "đi", "a Vietnamese word")
    n.fcitx.send_signal(19)
    write(n, "abc"), time.sleep(1.6), write(n, "d"), n.still()
    assert written(n).endswith("abcd"), written(n)
    n.fcitx.kill(), n.fcitx.wait()
    write(n, "e"), n.still()
    assert written(n).endswith("abcde"), written(n)
    n.keys("enter"), n.still()
    assert any(l.startswith("nickname = ") and l.endswith("abcde") for l in saved(n)), saved(n)


def test_not_for_passwords(n):
    start(n)
    n.msg("do", "apps"), n.still()
    n.use("bamboo"), write(n, "dd"), n.still()
    n.until(lambda: n.menu()[0][2] == "> đ", "the search of the apps")
    n.keys("esc"), n.keys("esc"), n.still()
    n.keys("super", "l"), n.still()
    n.use("bamboo")
    # a field for a password gets the keys themselves
    write(n, "ddaa"), n.still()
    assert not words(n)


def written(n):
    """what is in the field, or in the search"""
    return next((l.split(" ", 1)[1] for l in n.msg("state").splitlines() if l.startswith("writes")), "").strip("\n")


if shutil.which("fcitx5"):
    for test in test_vietnamese, test_chinese, test_it_may_go, test_not_for_passwords:
        test.nest = dict(config=BASE, before=fcitx)
else:
    del test_vietnamese, test_chinese, test_it_may_go, test_not_for_passwords
