"""Files between the desktop and apps, in both directions."""
import itertools, os, signal, time

from nest import LEFT
from t_icons import NEW, at, before, desk, icons

FREE = NEW + "window_mode = free\nicons_order = own\n"


def hold(n, start, *way):
    """takes something and goes there, without letting go"""
    n.go(*start), n.msg("button", LEFT, 1)
    for x, y in way:
        for i in range(1, 6):
            n.go(start[0] + (x - start[0]) * i / 5, start[1] + (y - start[1]) * i / 5), time.sleep(.02)
        start = x, y


def let_go(n):
    n.msg("button", LEFT, 0), n.still()


def pull(n, title, to):
    """takes what an app gives away, and waits for the app before letting go: without a graphics card it needs a moment.
    GTK only begins while the mouse moves, and not in the first 100 ms."""
    begun = lambda: sum(l.startswith("drag begins") for l in n.heard(title))
    was = begun()
    hold(n, middle(n, title), to)
    wiggle = itertools.cycle([1, 0])
    n.until(lambda: n.go(to[0] + next(wiggle), to[1]) or begun() > was, f"{title} to begin")
    time.sleep(.4), let_go(n)


def middle(n, title):
    x, y, w, h = n.window(title).area
    return x + w // 2, y + h // 2


def names(n):
    return sorted(p.name for p in desk(n).iterdir() if not p.name.startswith("."))


def said(n, app, what):
    return sum(what in line for line in n.heard(app))


def hear(n, app, what):
    n.until(lambda: said(n, app, what), f"{app} to say {what!r}, it says {n.heard(app)[-6:]}")


def beside(n, title):
    """somewhere on the desktop where no window is"""
    x, y, w, h = n.window(title).area
    return (x + w + 200, y + h // 2) if x + w < 1500 else (x - 200, y + h // 2)


def test_into_an_app(n):
    n.app("box", "--take"), n.still()
    old, all = at(n, "a.txt"), names(n)
    n.drag(old, middle(n, "box"), pause=.03)
    hear(n, "box", f"got {desk(n)}/a.txt")
    # nothing on the desktop has changed, and the mouse is free again
    n.still()
    assert at(n, "a.txt") == old and names(n) == all
    n.click(*middle(n, "box")), hear(n, "box", "pressed 1")
    # an odd name, and more than one; the trash itself is no file
    n.click(1880, 1040), n.click(*at(n, "a.txt"))
    n.msg("key", 29, 1)
    for name in "it's odd $(touch x).txt", "Box", "Trash":
        n.click(*at(n, name))
    n.msg("key", 29, 0)
    n.drag(at(n, "a.txt"), middle(n, "box"), pause=.03)
    hear(n, "box", f"got {desk(n)}/Box {desk(n)}/a.txt {desk(n)}/it's odd $(touch x).txt")
    # only through it and out again
    hold(n, at(n, "b.png"), middle(n, "box")), hear(n, "box", "files come")
    count = said(n, "box", "got")
    n.go(*beside(n, "box")), let_go(n)
    n.until(lambda: said(n, "box", "files leave") >= 1, "the app to hear that they are gone")
    assert said(n, "box", "got") == count
    # the home folder is ours alone
    hold(n, at(n, "Home"), middle(n, "box")), let_go(n)
    assert said(n, "box", "got") == count


def test_changed_my_mind(n):
    n.app("box", "--take"), n.still()
    old = at(n, "a.txt")
    hold(n, old, middle(n, "box")), hear(n, "box", "files come")
    n.keys("esc"), let_go(n)
    # the mouse is an ordinary one again, even if it hasn't moved since
    n.msg("button", LEFT, 1), n.msg("button", LEFT, 0), hear(n, "box", "pressed 1")
    assert at(n, "a.txt") == old and not said(n, "box", "got") and not said(n, "box", "down Escape")
    # the next one works
    n.drag(at(n, "a.txt"), middle(n, "box"), pause=.03), hear(n, "box", f"got {desk(n)}/a.txt")
    # an app that takes nothing, and one that dies below the files
    n.app("wall"), n.still()
    n.drag(at(n, "b.png"), middle(n, "wall"), pause=.03), n.still()
    hold(n, at(n, "a.txt"), middle(n, "wall")), n.apps["wall"].kill()
    n.until(lambda: len(n.state()) == 1, "it to go")
    let_go(n), n.click(*middle(n, "box")), hear(n, "box", "pressed 1")


def test_out_of_an_app(n):
    (n.dir / "ä b.txt").write_text("from afar"), (n.dir / "a.txt").write_text("another a"), (n.dir / "Deep").mkdir(), (n.dir / "Deep/in").write_text("x")
    uri = lambda name: f"file://{n.dir}/{name}\r\n"
    n.app("files", "--give", uri("%C3%A4%20b.txt") + uri("a.txt") + uri("Deep")), n.still()
    spot = beside(n, "files")
    pull(n, "files", spot)
    n.until(lambda: len(names(n)) == 9, f"three more, there is {names(n)}")
    assert (desk(n) / "ä b.txt").read_text() == "from afar" and (desk(n) / "Deep/in").exists()
    # nothing is written over, and nothing is taken away
    assert (desk(n) / "a.txt").read_text() == "a.txt" and (desk(n) / "a 2.txt").read_text() == "another a" and (n.dir / "a.txt").exists()
    hear(n, "files", "drag ends ['none', 'copy'] False")
    # they are where they were let go
    x, y = at(n, "ä b.txt")
    assert abs(x - spot[0]) < 120 and abs(y - spot[1]) < 120, (x, y, spot)
    # into a folder; the trash takes nothing
    pull(n, "files", at(n, "Box"))
    n.until(lambda: sorted(p.name for p in (desk(n) / "Box").iterdir()) == ["Deep", "a.txt", "ä b.txt"], "them in the folder")
    pull(n, "files", at(n, "Trash")), hear(n, "files", "drag cancelled")
    assert len(names(n)) == 9


def test_quick_hand(n):
    """An app may only begin once the mouse stands still already. Wherever it is then, that counts."""
    (n.dir / "late.txt").write_text("late")
    n.app("files", "--give", f"file://{n.dir}/late.txt\r\n"), n.still()
    begun = lambda: sum(l.startswith("drag begins") for l in n.heard("files"))
    for ms in range(12, 28, 2):
        had, was = len(names(n)), begun()
        n.drag(middle(n, "files"), beside(n, "files"), pause=ms / 1000)
        time.sleep(.2)
        if begun() > was:
            n.until(lambda: len(names(n)) > had, f"the file, after {ms} ms between two moves")
    assert len(names(n)) > 8, "not one drag began"


def test_too_quick(n):
    """The button is up again before the app asks for its drag. It has to hear a no, or it waits for the end of it forever."""
    (n.dir / "late.txt").write_text("late")
    n.app("files", "--give", f"file://{n.dir}/late.txt\r\n", "--give-slowly"), n.still()
    n.drag(middle(n, "files"), beside(n, "files"), pause=.04)
    hear(n, "files", "drag begins"), hear(n, "files", "drag cancelled")
    # and the next one works
    pull(n, "files", beside(n, "files"))
    n.until(lambda: "late.txt" in names(n), "the file")


def test_what_does_not_fit(n):
    here = f"file://{desk(n)}/a.txt\r\n"
    n.app("same", "--give", here), n.still()
    all = names(n)
    # a file that is there already
    pull(n, "same", beside(n, "same")), hear(n, "same", "drag ends ['none', 'copy']")
    n.msg("do", "close"), n.until(lambda: not n.state(), "it to close")
    # only an address, and a file that doesn't exist
    for title, text, why in [("web", "https://example.org/\r\n", "only an address"), ("gone", "file:///no/such/file\r\n", "No such file")]:
        n.app(title, "--give", text), n.still()
        pull(n, title, beside(n, title))
        n.until(lambda: any("That didn't work" in line and why.lower() in line.lower() for line in notes(n)), f"a word about {title}, there is {notes(n)}")
        n.msg("do", "close"), n.until(lambda: not n.state(), "it to close")
    # one that can only be moved: we don't do that, so it hears no at once
    n.app("mover", "--give", here, "--give-moves"), n.still()
    pull(n, "mover", beside(n, "mover")), hear(n, "mover", "drag cancelled")
    # plain text is no file
    n.app("text", "--drag", "words"), n.still()
    pull(n, "text", beside(n, "text")), hear(n, "text", "drag cancelled")
    assert names(n) == all


def notes(n):
    n.state()
    return [" ".join(v) for k, v in n.raw.items() if k.startswith("note")] + (n.dir / "log").read_text().splitlines()


def test_silent_app(n):
    """An app that stops right after the drop holds up nobody."""
    n.app("files", "--give", f"file://{n.dir}/log\r\n"), n.still()
    hold(n, middle(n, "files"), beside(n, "files"))
    n.apps["files"].send_signal(signal.SIGSTOP)
    n.msg("button", LEFT, 0)
    began = time.time()
    n.msg("get", "gaps")
    assert time.time() - began < 1
    time.sleep(5.5)
    n.apps["files"].send_signal(signal.SIGCONT)
    # the folder is looked after again, and the next drop counts
    (desk(n) / "later.txt").write_text("")
    at(n, "later.txt")
    pull(n, "files", beside(n, "files"))
    n.until(lambda: "log" in names(n), "the file")


def test_late_app(n):
    """An app that asks late gets what was dropped on it, not what is in the hand by now."""
    n.app("box", "--take"), n.still()
    hold(n, at(n, "a.txt"), middle(n, "box")), hear(n, "box", "files come")
    time.sleep(.3)  # it says yes a moment later
    n.apps["box"].send_signal(signal.SIGSTOP), let_go(n)
    x, y = at(n, "b.png")
    hold(n, (x, y), (x + 40, y + 60))
    n.apps["box"].send_signal(signal.SIGCONT)
    hear(n, "box", f"got {desk(n)}/a.txt"), let_go(n)
    assert not said(n, "box", "b.png")


def test_odd_drops(n):
    uri = lambda path: f"file://{path}\r\n"
    # one of three can't be read, and the others come
    for name in "one.txt", "two.txt", "three.txt":
        (n.dir / name).write_text(name)
    (n.dir / "two.txt").chmod(0)
    n.app("files", "--give", "".join(uri(n.dir / name) for name in ("one.txt", "two.txt", "three.txt"))), n.still()
    pull(n, "files", beside(n, "files"))
    n.until(lambda: {"one.txt", "three.txt"} <= set(names(n)), "those that can be read")
    n.until(lambda: any("That didn't work" in line for line in notes(n)), "a word about the other")
    hear(n, "files", "drag ends ['none', 'copy']")
    assert "two.txt" not in names(n)
    # the overview is in front by now
    count = len(names(n))
    hold(n, middle(n, "files"), beside(n, "files")), n.keys("super", "o"), let_go(n)
    hear(n, "files", "drag cancelled"), time.sleep(.5)
    assert len(names(n)) == count
    n.keys("esc"), n.still(), n.msg("do", "close"), n.until(lambda: not n.state(), "it to close")
    # a folder on itself, and the whole disk
    for title, path, to in [("itself", desk(n) / "Box", "Box"), ("disk", "/", None)]:
        n.app(title, "--give", uri(path)), n.still()
        pull(n, title, at(n, to) if to else beside(n, title)), hear(n, title, "drag cancelled")
        n.msg("do", "close"), n.until(lambda: not n.state(), "it to close")
    assert len(names(n)) == count and not list((desk(n) / "Box").iterdir())
    # a new account has no folder for the desktop yet
    desk(n).rename(n.dir / "gone"), time.sleep(1.5)
    n.app("first", "--give", uri(n.dir / "one.txt")), n.still()
    pull(n, "first", beside(n, "first"))
    n.until(lambda: desk(n).is_dir() and names(n) == ["one.txt"], "a folder with the file")


def test_over_the_bar(n):
    """Resting on a workspace or a window in the bar brings it up, with the files still in the hand."""
    n.app("box", "--take"), n.still(), n.keys("super", "2"), n.still()
    hold(n, at(n, "a.txt"), n.bar("workspace0"))
    n.until(lambda: (n.state(), n.ws)[1] == 1, "the first workspace")
    n.go(*middle(n, "box")), time.sleep(.1), let_go(n)
    hear(n, "box", f"got {desk(n)}/a.txt")
    # going over it on the way is not resting
    n.keys("super", "2"), n.still()
    hold(n, at(n, "a.txt"), n.bar("workspace0")), n.go(900, 700), time.sleep(.7), let_go(n)
    assert (n.state(), n.ws)[1] == 2


for test in [test_into_an_app, test_changed_my_mind, test_out_of_an_app, test_quick_hand, test_too_quick, test_what_does_not_fit, test_silent_app, test_late_app, test_odd_drops, test_over_the_bar]:
    test.nest = dict(config=FREE, before=before)
