"""Speaks the Wayland protocol by hand: asks for screen pictures (well or badly), or to hear when nobody is there."""

import os
import socket
import struct
import sys

bad = "bad" in sys.argv
s = socket.socket(socket.AF_UNIX)
s.connect(f"{os.environ['XDG_RUNTIME_DIR']}/{os.environ['WAYLAND_DISPLAY']}")
buf, last = b"", 1


def send(obj, op, *args, fds=()):
    body = b""
    for a in args:
        if isinstance(a, str):
            raw = a.encode() + b"\0"
            body += struct.pack("I", len(raw)) + raw + b"\0" * (-len(raw) % 4)
        else:
            body += struct.pack("i" if a < 0 else "I", a)
    socket.send_fds(s, [struct.pack("II", obj, (8 + len(body)) << 16 | op) + body], list(fds))


def new():
    global last
    last += 1
    return last


def events():
    global buf
    while True:
        while len(buf) >= 8:
            obj, word = struct.unpack("II", buf[:8])
            size = word >> 16
            if len(buf) < size:
                break
            body, buf = buf[8:size], buf[size:]
            yield obj, word & 0xffff, body
        data = s.recv(65536)
        if not data:
            sys.exit("disconnected")
        buf += data


stream = events()


def wait(obj, op):
    for o, p, body in stream:
        if o == 1 and p == 0:
            sys.exit(f"protocol error {struct.unpack('II', body[:8])}")
        if (o, p) == (obj, op):
            return body


registry, sync = new(), new()
send(1, 1, registry), send(1, 0, sync)
names = {}
for o, p, body in stream:
    if o == registry and p == 0:
        name, n = struct.unpack("II", body[:8])
        names[body[8:8 + n - 1].decode()] = name
    if o == sync:
        break


def bind(interface, version):
    i = new()
    send(registry, 0, names[interface], interface, version, i)
    return i


if "idle" in sys.argv:
    seat, notifier, note = bind("wl_seat", 1), bind("ext_idle_notifier_v1", 1), new()
    send(notifier, 1, note, 400, seat)
    print("idler ready", flush=True)
    while True:
        for word in ("idle", "back"):
            wait(note, word == "back")
            print("idler", word, flush=True)

shm, output, manager = bind("wl_shm", 1), bind("wl_output", 1), bind("zwlr_screencopy_manager_v1", 3)
fd = os.memfd_create("x")
for i in range(3):
    frame = new()
    send(manager, 1, frame, 0, output, 100, 50, 64, 32)
    fmt, w, h, stride = struct.unpack("4I", wait(frame, 0))
    os.ftruncate(fd, stride * h)
    pool, buffer = new(), new()
    send(shm, 0, pool, stride * h, fds=[fd])
    send(pool, 0, buffer, 0, w, h - bad, stride, fmt)
    print("copier waits", w, h, flush=True)
    send(frame, 2, buffer)
    wait(frame, 2)
    print("copier got", os.pread(fd, 3, 0).hex(), flush=True)
    send(frame, 1)
