"""More apps at once than RuneWM can have files open."""

import socket
import subprocess
import time
from pathlib import Path

from t_stress import files, quick, settled


def test_a_crowd_at_the_door(n):
    n.expected += ["open files"]
    n.app("bystander")
    before = settled(n)
    subprocess.run(["prlimit", f"--nofile={before + 30}:", "--pid", str(n.wm.pid)], check=True)
    crowd = []
    for _ in range(60):
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(1)
        s.connect(str(Path(n.env["XDG_RUNTIME_DIR"]) / n.env["WAYLAND_DISPLAY"]))
        crowd.append(s)
    time.sleep(.5)
    assert n.wm.poll() is None, "RuneWM died"
    for s in crowd:
        s.close()
    n.until(lambda: files(n) <= before + 6, f"files to be closed, {before} before, {files(n)} now")
    quick(n)
    n.app("late")
