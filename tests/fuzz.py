"""An app that speaks Wayland well and means nothing by it: fuzz.py <seed> <seconds>

It opens a proper window, then sends whatever the protocol files allow, in any order, with odd numbers in it.
"""

import array
import glob
import os
import random
import socket
import struct
import sys
import time
import xml.etree.ElementTree as XML

FILES = ["/usr/share/wayland/wayland.xml", *glob.glob("/usr/share/wayland-protocols/**/*.xml", recursive=True),
         *glob.glob(os.path.expanduser("~/.cargo/registry/src/*/wayland-protocols-*/**/*.xml"), recursive=True)]
# these would lock the session or type on the keyboard, which is what they are for
LEFT_OUT = {"ext_session_lock_manager_v1", "zwp_virtual_keyboard_manager_v1", "zwlr_virtual_pointer_manager_v1", "zwp_input_method_manager_v2"}


class Interface:
    def __init__(self, node):
        self.version = int(node.get("version"))
        self.requests, self.events = ([(m.get("name"), int(m.get("since", 1)), m.get("type") == "destructor", [a.attrib for a in m.findall("arg")])
                                       for m in node.findall(kind)] for kind in ("request", "event"))
        self.enums = {e.get("name"): [int(v.get("value"), 0) for v in e.findall("entry")] for e in node.findall("enum")}


def protocols():
    known = {}
    for file in FILES:
        for node in XML.parse(file).getroot().findall("interface"):
            new = Interface(node)
            if node.get("name") not in known or known[node.get("name")].version < new.version:
                known[node.get("name")] = new
    return known


KNOWN = protocols()
NUMBERS = [0, 1, 2, 3, 10, 64, 100, 300, 1000, -1, -100, 4096, 65535, 65536, 2**31 - 1, -2**31]


def text(s):
    raw = s.encode() + b"\0"
    return struct.pack("I", len(raw)) + raw + b"\0" * (-len(raw) % 4)


class Client:
    def __init__(self, rng, door=None):
        self.rng, self.next, self.objects, self.globals, self.data, self.error = rng, 2, {1: ("wl_display", 1)}, {}, b"", None
        self.serial = 0
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(door or os.path.join(os.environ["XDG_RUNTIME_DIR"], os.environ["WAYLAND_DISPLAY"]))
        self.sock.settimeout(1)
        self.registry = self.new("wl_registry", 1)
        self.send(1, 1, struct.pack("I", self.registry))
        self.sync()

    def new(self, name, version):
        self.objects[self.next] = (name, version)
        self.next += 1
        return self.next - 1

    def send(self, to, op, body=b"", fds=()):
        head = struct.pack("II", to, (len(body) + 8) << 16 | op)
        self.sock.settimeout(5)
        done = self.sock.sendmsg([head + body], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", fds))] if fds else [])
        self.sock.sendall((head + body)[done:])

    def call(self, to, name, *parts, fds=()):
        """a proper request by its name"""
        op = [r[0] for r in KNOWN[self.objects[to][0]].requests].index(name)
        self.send(to, op, b"".join(p if isinstance(p, bytes) else struct.pack("i" if p < 0 else "I", p) for p in parts), fds)

    def read(self, wait=0.0):
        self.sock.settimeout(wait or 0.0001)
        try:
            data, extra, _, _ = self.sock.recvmsg(65536, 1024)
        except (TimeoutError, BlockingIOError):
            return
        if not data:
            raise ConnectionResetError
        for _, _, raw in extra:
            for fd in array.array("i", raw[:len(raw) // 4 * 4]):
                os.close(fd)
        self.data += data
        while len(self.data) >= 8:
            who, rest = struct.unpack("II", self.data[:8])
            size, op = rest >> 16, rest & 0xffff
            if len(self.data) < size:
                break
            body, self.data = self.data[8:size], self.data[size:]
            self.event(who, op, body)

    def event(self, who, op, body):
        name, version = self.objects.get(who, ("", 0))
        if who == 1 and op == 0:
            length = struct.unpack("I", body[8:12])[0]
            self.error = f"{self.objects.get(struct.unpack('I', body[:4])[0])}: {body[12:12 + length - 1].decode(errors='replace')}"
        elif who == 1 and op == 1:
            self.objects.pop(struct.unpack("I", body)[0], None)
        elif who == self.registry and op == 0:
            number, length = struct.unpack("II", body[:8])
            self.globals[body[8:8 + length - 1].decode()] = (number, struct.unpack("I", body[-4:])[0])
        elif name == "xdg_surface":
            self.serial = struct.unpack("I", body)[0]
            self.call(who, "ack_configure", self.serial)
        elif name == "xdg_wm_base":
            self.call(who, "pong", struct.unpack("I", body)[0])
        elif name in KNOWN and op < len(KNOWN[name].events):
            # things the server makes, such as what is on the clipboard
            for arg in KNOWN[name].events[op][3]:
                if arg["type"] == "new_id" and arg.get("interface") and len(body) >= 4:
                    self.objects[struct.unpack("I", body[:4])[0]] = (arg["interface"], version)
                break

    def sync(self):
        done = self.new("wl_callback", 1)
        self.send(1, 0, struct.pack("I", done))
        end = time.time() + 5
        while done in self.objects and time.time() < end:
            self.read(.2)
        assert done not in self.objects or self.error, f"no answer for five seconds after {getattr(self, 'last', None)}"

    def bind(self, name):
        number, version = self.globals[name]
        version = min(version, KNOWN[name].version)
        new = self.new(name, version)
        self.send(self.registry, 0, struct.pack("I", number) + text(name) + struct.pack("II", version, new))
        return new

    def buffer(self, shm, w, h, length=None):
        fd = os.memfd_create("fuzz")
        os.ftruncate(fd, w * h * 4 if length is None else length)
        pool = self.new("wl_shm_pool", self.objects[shm][1])
        self.call(shm, "create_pool", pool, w * h * 4, fds=[fd])
        made = self.new("wl_buffer", 1)
        self.call(pool, "create_buffer", made, 0, w, h, w * 4, 0)
        return made, fd

    def window(self):
        compositor, shm, base = (self.bind(n) for n in ("wl_compositor", "wl_shm", "xdg_wm_base"))
        surface = self.new("wl_surface", self.objects[compositor][1])
        self.call(compositor, "create_surface", surface)
        shell = self.new("xdg_surface", self.objects[base][1])
        self.call(base, "get_xdg_surface", shell, surface)
        top = self.new("xdg_toplevel", self.objects[base][1])
        self.call(shell, "get_toplevel", top)
        self.call(top, "set_title", text("fuzz"))
        self.call(surface, "commit")
        self.sync()
        made, fd = self.buffer(shm, 200, 100)
        self.call(surface, "attach", made, 0, 0)
        self.call(surface, "commit")
        self.sync()
        return surface, shm, fd

    def argument(self, arg, fds):
        rng, kind = self.rng, arg["type"]
        if kind in ("int", "uint"):
            if arg.get("enum") and rng.random() < .95:
                owner, _, enum = arg["enum"].rpartition(".")
                values = KNOWN[owner or self.now].enums.get(enum)
                if values:
                    return struct.pack("I", rng.choice(values) & 0xffffffff)
            if "serial" in arg["name"]:
                return struct.pack("I", self.serial)
            n = rng.randrange(0, 400) if rng.random() < .8 else rng.choice(NUMBERS)
            return struct.pack("I", n & 0xffffffff)
        if kind == "fixed":
            return struct.pack("i", rng.choice([0, 256, 25600, 51200, -256, 1, 2**31 - 1, -2**31, rng.randrange(0, 500 * 256)]))
        if kind == "string":
            return text(rng.choice(["", "a", "text/plain", "fuzz", "雪風" * 9, "x" * 3000, "%s%n", "\x01\x02", "/dev/zero"]))
        if kind == "array":
            raw = rng.randbytes(rng.choice([0, 4, 7, 100]))
            return struct.pack("I", len(raw)) + raw + b"\0" * (-len(raw) % 4)
        if kind == "fd":
            fd = os.memfd_create("fuzz") if rng.random() < .8 else os.open("/dev/null", os.O_RDWR)
            if rng.random() < .8:
                try:
                    os.ftruncate(fd, rng.choice([0, 1, 4096, 400000]))
                except OSError:
                    pass
            fds.append(fd)
            return b""
        if kind == "object":
            fit = [i for i, (name, _) in self.objects.items() if name == arg.get("interface")]
            if fit and rng.random() < .95:
                return struct.pack("I", rng.choice(fit))
            return struct.pack("I", 0 if arg.get("allow-null") or rng.random() < .5 else rng.choice(list(self.objects)))
        # a new one
        return struct.pack("I", self.new(arg["interface"], self.version))

    def nonsense(self):
        rng = self.rng
        who = rng.choice([i for i in self.objects if i not in (1, self.registry)])
        self.now, self.version = self.objects[who]
        if self.now not in KNOWN:
            return
        able = [(op, r) for op, r in enumerate(KNOWN[self.now].requests) if r[1] <= self.version and (not r[2] or rng.random() < .1)]
        if not able:
            return
        op, (name, _, ends, args) = rng.choice(able)
        if any(a["type"] == "new_id" and not a.get("interface") for a in args):
            return
        fds = []
        body = b"".join(self.argument(a, fds) for a in args)
        self.log = f"{self.now}.{name}"
        self.last = (getattr(self, "last", []) + [f"{who}:{self.log} {body.hex()[:60]} fds={len(fds)}"])[-6:]
        try:
            self.send(who, op, body, fds)
        finally:
            for fd in fds:
                os.close(fd)
        if ends and rng.random() < .97:
            # a good app forgets it, too
            self.objects.pop(who, None)


def main(seed, seconds):
    rng = random.Random(seed)
    end, lives, sent, ends, used = time.time() + seconds, 0, 0, {}, set()
    while time.time() < end:
        lives += 1
        client = Client(rng)
        try:
            os.close(client.window()[2])
            names = [n for n in client.globals if n in KNOWN and n not in LEFT_OUT]
            for name in rng.sample(names, rng.randrange(len(names) + 1)):
                client.bind(name)
            for _ in range(rng.choice([20, 200, 2000])):
                client.nonsense()
                used.add(client.log)
                sent += 1
                if rng.random() < .2:
                    client.read()
            client.sync()
        except (ConnectionResetError, BrokenPipeError, TimeoutError):
            try:
                client.read(.1)
            except OSError:
                pass
        why = (client.error or "left by itself").split(":")[0]
        ends[why] = ends.get(why, 0) + 1
        client.sock.close()
    print(f"note: seed {seed}: {lives} apps sent {sent} requests of {len(used)} kinds")


if __name__ == "__main__":
    Client.log = ""
    main(int(sys.argv[1]), float(sys.argv[2]))
