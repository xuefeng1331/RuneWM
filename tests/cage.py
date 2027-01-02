"""Puts whoever imports this, and all it starts, into a cage with this much memory and no swap. Without it a test that
goes wrong takes the memory of the whole PC, and then the kernel ends the desktop you are looking at. It has happened."""

import os
import shutil
import subprocess
import sys

CAGE = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=5G", "-p", "MemorySwapMax=0"]

# in front of a program: the kernel ends it when the test that started it is gone, however that happened
LEASH = ["setpriv", "--pdeathsig", "KILL", "--"]

if not os.environ.get("RUNEWM_CAGED"):
    os.environ["RUNEWM_CAGED"] = "1"
    if not shutil.which(CAGE[0]) or subprocess.run([*CAGE, "true"], capture_output=True).returncode:
        sys.exit("the tests need systemd-run to limit their memory; RUNEWM_CAGED=1 runs them without a limit, at your own risk")
    os.execvp(CAGE[0], [*CAGE, *sys.orig_argv])


def peak():
    """the most memory the whole cage ever had, in MB"""
    with open("/proc/self/cgroup") as own:
        path = own.read().strip().split(":")[-1]
    try:
        with open(f"/sys/fs/cgroup{path}/memory.peak") as most:
            return int(most.read()) >> 20
    except OSError:
        return 0  # no cage, as on GitHub
