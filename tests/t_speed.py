"""How fast it is, and what it takes. Fails if a number gets clearly worse: each limit is about twice of what it was on a quiet PC."""

import os
import time

from nest import BINARY
from t_stress import MANY, memory


def spent(n):
    """processor time of all threads so far, in ms"""
    user, system = open(f"/proc/{n.wm.pid}/stat").read().rsplit(")", 1)[1].split()[11:13]
    return (int(user) + int(system)) * 1000 / os.sysconf("SC_CLK_TCK")


def frames(n):
    return int(n.msg("state").split("\nframes ")[1].split()[0])


def fill(n, count):
    n.spawn(["/usr/bin/python3", "-c", MANY, str(count)])
    n.until(lambda: len(n.state()) == count, f"{count} windows", 40)
    n.until(lambda: all(w.drawn == w.content[2:] for w in n.state() if "visible" in w.flags), "all of them to be drawn", 40)
    n.still()
    time.sleep(1)


def moving(n, how, times=5):
    """ms of processor per frame while it happens again and again"""
    (time_before, before) = spent(n), frames(n)
    for _ in range(times):
        for what in how:
            # not by asking whether it still moves: with many windows that takes longer than a frame
            n.msg("do", *what.split()), time.sleep(.5)
    drawn = frames(n) - before
    assert drawn > times * len(how) * 8, f"only {drawn} frames"
    return (spent(n) - time_before) / drawn


def speed(n, count, *most):
    fill(n, count)
    own = memory(n)
    # nobody does anything: only the numbers in the bar are drawn, every two seconds
    time_before, before = spent(n), frames(n)
    time.sleep(5)
    idle, drawn = (spent(n) - time_before) / 5, frames(n) - before
    took = [moving(n, ["workspace 2", "workspace 1"]), moving(n, ["overview", "overview"]), moving(n, ["settings bar", "settings windows"])]
    print(f"note: {count} windows: ms a frame {took[0]:.2f} between workspaces, {took[1]:.2f} in the overview, {took[2]:.2f} in the settings; "
          f"idle {idle:.1f} ms a second, {drawn} frames; {own:.0f} MB")
    assert drawn <= 4, f"{drawn} frames although nothing changes"
    # a build for looking for mistakes is about three times as slow
    slow = 3 if BINARY.parent.name in ("debug", "dbg") else 1
    assert idle < 10 * slow, f"{idle} ms a second for nothing"
    assert all(t < m * slow for t, m in zip(took, most)), (took, most)
    assert own < 160, own


def test_speed_1(n):
    speed(n, 1, 1.5, 1.5, 10)


def test_speed_50(n):
    speed(n, 50, 8, 3, 18)


def test_speed_100(n):
    speed(n, 100, 15, 4, 27)


for test in [test_speed_1, test_speed_50, test_speed_100]:
    test.nest, test.needs = dict(config="start =\nsnow = off\n"), ["/dev/dri"]
