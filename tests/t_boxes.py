"""Apps in a sandbox, the way Flatpak tells about them: wp_security_context_v1."""

import os
import random
import socket
import subprocess
import tempfile
from pathlib import Path

from fuzz import Client, text
from nest import PLAIN
from t_stress import files, quick, settled

# what nobody in a sandbox gets: pictures of the screen, the clipboard of others, typing for the user, the lock, and lying on top of everything
HIDDEN = {"zwlr_screencopy_manager_v1", "zwlr_data_control_manager_v1", "zwp_virtual_keyboard_manager_v1",
          "zwp_input_method_manager_v2", "ext_session_lock_manager_v1", "zwlr_layer_shell_v1", "wp_security_context_manager_v1"}


def door(n):
    return str(Path(n.env["XDG_RUNTIME_DIR"]) / n.env["WAYLAND_DISPLAY"])


def tell(n, listener, closes, app="org.example.App"):
    """somebody outside says: who comes through here is this app"""
    c = Client(random.Random(1), door(n))
    manager = c.bind("wp_security_context_manager_v1")
    context = c.new("wp_security_context_v1", 1)
    c.call(manager, "create_listener", context, fds=[listener, closes])
    c.call(context, "set_sandbox_engine", text("org.flatpak"))
    c.call(context, "set_app_id", text(app))
    c.call(context, "commit")
    c.sync()
    assert not c.error, c.error


def box(n, app="org.example.App"):
    """a door for this app, and what keeps it open"""
    path = str(n.dir / app)
    listener = socket.socket(socket.AF_UNIX)
    listener.bind(path), listener.listen()
    closes, ours = os.pipe()
    tell(n, listener.fileno(), closes, app)
    listener.close(), os.close(closes)
    return path, ours


def test_a_box_has_fewer_doors(n):
    path, ours = box(n)
    outside, inside = Client(random.Random(1), door(n)), Client(random.Random(1), path)
    assert set(outside.globals) - set(inside.globals) == HIDDEN, set(outside.globals) ^ set(inside.globals)
    for name in ("wl_compositor", "xdg_wm_base", "wl_seat", "wl_data_device_manager", "zwp_text_input_manager_v3"):
        assert name in inside.globals, name
    # knowing the number of a door isn't enough to get in
    for name in sorted(HIDDEN):
        sly = Client(random.Random(1), path)
        sly.globals[name] = outside.globals[name]
        try:
            sly.bind(name), sly.sync()
            thrown_out = bool(sly.error)
        except ConnectionError:
            thrown_out = True  # before it could read why
        assert thrown_out, f"{name} could be had from inside"
    # the sandbox is gone: nobody comes in any more, who is in stays
    os.close(ours)
    n.until(lambda: shut(path), "the door to be shut")
    inside.sync()
    assert not inside.error
    quick(n)


def shut(path):
    """whether nobody answers there"""
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(.3)
    try:
        s.connect(path)
        s.sendall(b"\1\0\0\0\0\0\x0c\0\2\0\0\0")
        return not s.recv(8)
    except OSError:
        return True
    finally:
        s.close()


def test_a_box_that_is_trusted(n):
    path, ours = box(n, "org.example.Typer")
    outside, inside = Client(random.Random(1), door(n)), Client(random.Random(1), path)
    # even so it can't tell stories about others
    assert set(outside.globals) - set(inside.globals) == {"wp_security_context_manager_v1"}, set(outside.globals) ^ set(inside.globals)
    os.close(ours)


test_a_box_that_is_trusted.nest = {"config": PLAIN + "trusted_apps = org.example.Other, org.example.Typer\n"}


def test_boxes_that_are_broken(n):
    """What isn't a door at all, and a door that too many want to go through."""
    n.expected += ["sandbox"]
    n.app("bystander")
    before = settled(n)
    with tempfile.TemporaryFile() as file, socket.socket(socket.AF_UNIX) as loose, socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as other:
        for bad in (file, loose, other):
            # a pipe is no door either
            closes, ours = os.pipe()
            tell(n, bad.fileno(), closes)
            tell(n, closes, bad.fileno())
            quick(n)
            os.close(closes), os.close(ours)
    path, ours = box(n)
    crowd = []
    subprocess.run(["prlimit", f"--nofile={files(n) + 20}:", "--pid", str(n.wm.pid)], check=True)
    for _ in range(40):
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(1)
        crowd.append(s)
        try:
            s.connect(path)
        except ConnectionRefusedError:
            break  # too many: this door is closed, and only this one
    for s in crowd:
        s.close()
    subprocess.run(["prlimit", "--nofile=1024:", "--pid", str(n.wm.pid)], check=True)
    quick(n)
    os.close(ours)
    n.app("late")
    n.keys("super", "shift", "q")
    n.until(lambda: n.win("bystander") and not n.win("late"), "only the first one to be there")
    n.until(lambda: files(n) <= before + 6, f"files to be closed, {before} before, {files(n)} now")


def test_flatpak_says_so(n):
    """The real thing, if it is there: what OBS would get inside."""
    if not Path("/var/lib/flatpak/app/com.obsproject.Studio").exists():
        return print("OBS isn't installed")
    code = r"""
import os, socket, struct
s = socket.socket(socket.AF_UNIX)
s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
s.sendall(struct.pack("III", 1, 12 << 16 | 1, 2) + struct.pack("III", 1, 12 << 16, 3))
data = b""
while struct.pack("II", 3, 12 << 16) not in data:
    data += s.recv(65536)
for name in data.split(b"\0"):
    if b"_" in name and name.replace(b"_", b"").isalnum():
        print(name.decode())
"""
    out = subprocess.run(["flatpak", "run", "--command=python3", "com.obsproject.Studio", "-c", code], env=n.env, capture_output=True, text=True, timeout=30)
    assert "wl_compositor" in out.stdout, out
    assert not HIDDEN & set(out.stdout.split()), HIDDEN & set(out.stdout.split())


test_flatpak_says_so.nest = {"beside": True}
