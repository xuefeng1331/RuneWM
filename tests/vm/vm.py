"""A virtual PC with its own monitor, keyboard and mouse, to test what a hidden session can't: the real screen.
Needs QEMU: installed (qemu-system-x86, qemu-hw-display-virtio-vga), or its packages unpacked in $RUNEWM_QEMU."""
import base64, json, os, re, shutil, signal, socket, subprocess, sys, tempfile, time
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parents[1]))
from cage import LEASH  # noqa: E402

HERE = Path(__file__).resolve().parent
Q = Path(os.environ.get("RUNEWM_QEMU", "/")) / "usr"
BIN = os.environ.get("RUNEWM", str(HERE.parents[1] / "target/debug/runewm"))

class VM:
    def __init__(self, gpu="virtio-vga,xres=1280,yres=800", systemd=False, sleeps=False):
        # a device forgets everything in sleep, and the disk or the keyboard would be gone, unless it has a port of its own and is told not to
        ports = lambda n: ["-device", f"pcie-root-port,id=port{n},chassis={n}"] if sleeps else []
        keeps = lambda n: f",bus=port{n},x-pcie-pm-no-soft-reset=on" if sleeps else ""
        self.d = Path(tempfile.mkdtemp(prefix="runewm-vm-"))
        subprocess.run(["bash", HERE / "mkinit.sh", self.d / "init", self.d / "init.img"], check=True)
        env = dict(os.environ, LD_LIBRARY_PATH=str(Q / "lib"), QEMU_MODULE_DIR=str(Q / "lib/qemu"))
        self.p = subprocess.Popen([*LEASH, Q / "bin/qemu-system-x86_64", "-L", Q / "share/qemu", "-L", Q / "share/seabios", "-L", Q / "share/qemu-firmware",
            "-machine", "q35,accel=kvm", "-cpu", "host", "-smp", "4", "-m", "2048", "-nodefaults", "-no-user-config", "-nic", "none", "-display", "none",
            *ports(1), *ports(2), *ports(3), *ports(4),
            "-device", gpu, "-device", "virtio-keyboard-pci" + keeps(1), "-device", "virtio-mouse-pci" + keeps(2), "-device", "virtio-tablet-pci" + keeps(3),
            "-kernel", next(Path("/boot").glob("vmlinuz-*")), "-initrd", self.d / "init.img", "-append", "console=ttyS0 quiet loglevel=4 panic=-1 vt.global_cursor_default=0" + (f" runewm.systemd runewm.bin={Path(BIN).resolve().parent} systemd.show_status=0 systemd.gpt_auto=0" if systemd else ""),
            "-fsdev", "local,id=root,path=/,security_model=none,readonly=on,multidevs=remap", "-device", "virtio-9p-pci,fsdev=root,mount_tag=root" + keeps(4),
            "-serial", f"file:{self.d}/console", "-serial", f"unix:{self.d}/shell,server=on,wait=off", "-qmp", f"unix:{self.d}/qmp,server=on,wait=off"],
            env=env, stdout=open(self.d / "qemu", "w"), stderr=subprocess.STDOUT, start_new_session=True)
        self.q = self.connect("qmp"); self.qf = self.q.makefile("rw"); self.qf.readline(); self.qmp("qmp_capabilities")
        self.s = self.connect("shell"); self.s.settimeout(30)
        end = time.time() + 40
        while "guest is up" not in self.console():
            assert time.time() < end and self.p.poll() is None, "no boot\n" + self.console()[-3000:] + (self.d / "qemu").read_text()
            time.sleep(.1)
        time.sleep(.3)
    def console(self): return (self.d / "console").read_text(errors="replace")
    def connect(self, name):
        for _ in range(100):
            try:
                s = socket.socket(socket.AF_UNIX); s.connect(str(self.d / name)); return s
            except OSError: time.sleep(.05)
        raise RuntimeError((self.d / "qemu").read_text())
    def qmp(self, cmd, **args):
        self.qf.write(json.dumps(dict(execute=cmd, arguments=args)) + "\n"); self.qf.flush()
        while True:
            r = json.loads(self.qf.readline())
            if "return" in r: return r["return"]
            if "error" in r: raise RuntimeError(r["error"])
    def run(self, cmd, timeout=30):
        self.s.settimeout(timeout); self.s.sendall(cmd.encode() + b"\n"); got = b""
        while not (m := re.search(rb"<<done (\d+)>>", got)): got += self.s.recv(65536)
        out = got[:m.start()].decode(errors="replace").replace("\r", "")
        return "\n".join(l for l in out.split("\n") if l.strip() and l.strip() != cmd.strip())
    def shot(self, png):
        self.qmp("screendump", filename=str(self.d / "s.ppm")); subprocess.run(["magick", self.d / "s.ppm", png], check=True)
    def key(self, *names):
        ev = lambda n, d: dict(type="key", data=dict(down=d, key=dict(type="qcode", data=n)))
        self.qmp("input-send-event", events=[ev(n, True) for n in names]); time.sleep(.03)
        self.qmp("input-send-event", events=[ev(n, False) for n in reversed(names)]); time.sleep(.03)
    def type(self, text):
        for c in text: self.key({" ": "spc", "\n": "ret", "-": "minus", ".": "dot", "/": "slash"}.get(c, c))
    def move(self, dx, dy): self.qmp("input-send-event", events=[dict(type="rel", data=dict(axis=a, value=v)) for a, v in (("x", dx), ("y", dy))]); time.sleep(.02)
    def button(self, down, b="left"): self.qmp("input-send-event", events=[dict(type="btn", data=dict(down=down, button=b))]); time.sleep(.03)
    def start(self, env="", bin=BIN):
        self.run(f"openvt -f -c 3 -s -- env RUST_BACKTRACE=1 {env} {bin}")
    def log(self): return self.run("cat /run/state/runewm/log")
    def msg(self, *a): return self.run("env WAYLAND_DISPLAY=$(ls /run/user/0 | grep -m1 -x 'wayland-[0-9]') " + BIN + " msg " + " ".join(map(str, a)))
    def laptop(self):
        """gives it a lid and a touchpad; the function that comes back moves them"""
        self.run("modprobe uinput")
        # it may not see this folder, and a line to the shell has to be short
        text = base64.b64encode((HERE / "laptop.py").read_bytes()).decode()
        for i in range(0, len(text), 1000): self.run(f"echo {text[i:i + 1000]} >> /run/laptop.b64")
        self.run("base64 -d /run/laptop.b64 > /run/laptop.py; setsid python3 /run/laptop.py > /run/laptop-log 2>&1 &")
        end = time.time() + 10
        while self.run("test -p /run/laptop-do && echo yes") != "yes":
            assert time.time() < end, self.run("cat /run/laptop-log")
            time.sleep(.1)
        return lambda *words: self.run(f"echo {' '.join(map(str, words))} > /run/laptop-do")
    def __enter__(self): return self
    def __exit__(self, *_):
        if self.p.poll() is None: os.killpg(self.p.pid, signal.SIGKILL); self.p.wait()
        shutil.rmtree(self.d, ignore_errors=True)


def until(what, check, seconds=30):
    """a long time, as the PC may have other things to do; nothing waits longer than it has to"""
    end = time.time() + seconds
    while not (got := check()):
        assert time.time() < end, f"waited {seconds} s for {what}"
        time.sleep(.05)
    return got
