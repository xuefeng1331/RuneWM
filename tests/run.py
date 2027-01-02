#!/usr/bin/env python3
"""Runs every test_* function in tests/t_*.py, four at a time, each in its own hidden WM.

    tests/run.py [words in the test's name, or a whole file such as t_snap]

A test that needs a program or a file that isn't here is skipped. On a slow PC, TESTS_AT_ONCE=2 runs fewer of them together, and
TESTS_AGAIN=1 gives the ones that failed a second try, alone.
"""

import importlib
import os
import shutil
import sys
import time
import traceback
from concurrent.futures import ProcessPoolExecutor, as_completed
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cage  # noqa: E402
from nest import Nest  # noqa: E402


def missing(module, name):
    needs = getattr(getattr(importlib.import_module(module), name), "needs", [])
    return [what for what in needs if not shutil.which(what) and not (what[0] == "/" and os.path.exists(what))]


def run(module, name):
    start = time.time()
    test = getattr(importlib.import_module(module), name)
    import contextlib, io
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        try:
            with Nest(**getattr(test, "nest", {})) as n:
                test(n)
            ok = True
        except BaseException:
            ok = False
            traceback.print_exc(file=out)
    return name, ok, time.time() - start, out.getvalue()


if __name__ == "__main__":
    tests = [(p.stem, name) for p in sorted(Path(__file__).parent.glob("t_*.py"))
             for name in dir(importlib.import_module(p.stem)) if name.startswith("test_")]
    if sys.argv[1:]:
        tests = [t for t in tests if any(w in t[1] or w == t[0] for w in sys.argv[1:])]
    for t in list(tests):
        if gone := missing(*t):
            tests.remove(t)
            print(f"skip {t[1]}: no {' and no '.join(gone)} here")

    def go(tests, at_once):
        failed = []
        with ProcessPoolExecutor(at_once, max_tasks_per_child=1) as pool:
            jobs = {pool.submit(run, *t): t for t in tests}
            for job in as_completed(jobs):
                name, ok, took, out = job.result()
                print(f"{'ok  ' if ok else 'FAIL'} {name} ({took:.1f}s)", flush=True)
                if ok and out:
                    print("    " + "\n    ".join(out.splitlines()), flush=True)
                if not ok:
                    failed.append(jobs[job])
                    print("    " + "\n    ".join(out[-6000:].splitlines()), flush=True)
                    # a long state can push the reason out of the part above
                    print("    why: " + next((l for l in out.splitlines() if "Error: " in l and "ERROR" not in l), "?"), flush=True)
        return failed

    failed = go(tests, int(os.environ.get("TESTS_AT_ONCE", 4)))
    if failed and os.environ.get("TESTS_AGAIN"):
        print(f"once more, one by one: {' '.join(name for _, name in failed)}", flush=True)
        failed = go(failed, 1)
    print(f"{len(tests) - len(failed)} passed, {len(failed)} failed, {cage.peak()} MB of memory at most")
    sys.exit(bool(failed))
