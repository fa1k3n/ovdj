"""A computer whose power can be cut (#591): a small virtual machine with this computer's kernel and programs (read only), OV DJ Engine, the kit's updater, and
a disk of its own. The disk is served from here, so it is known what the machine had asked to be safe (a flush): of all that was written since, a cut
keeps some blocks and loses others, as a real disk or card may. Needs KVM. Nothing of it is on any network but two ports of 127.0.0.1."""
import lzma, os, pathlib, random, shutil, socket, struct, subprocess, sys, threading, time, urllib.request

from engine import Broken, free_port, make_music

ROOT = pathlib.Path(__file__).resolve().parents[2]
KERNEL = pathlib.Path("/lib/modules") / os.uname().release
MODULES = ["fs/netfs/netfs", "net/9p/9pnet", "net/9p/9pnet_virtio", "fs/9p/9p", "net/core/failover", "drivers/net/net_failover", "drivers/net/virtio_net"]
SIZE = 192 << 20
FLUSH = .04  # s: about what an SD card takes


def can():
    """Why there can be no such machine here, or None."""
    if not os.access("/dev/kvm", os.W_OK):
        return "no KVM"
    if not shutil.which("qemu-system-x86_64") or os.uname().machine != "x86_64":
        return "no qemu-system-x86_64"
    return None if (KERNEL / "vmlinuz").exists() else "no kernel to start"


class Disk:
    """A network block device (NBD) with a cache that a power cut empties."""

    def __init__(self, path, seed):
        self.path, self.d = path, random.Random(seed)
        raw = path.with_suffix(".img")
        with open(raw, "wb") as f:
            f.truncate(SIZE)
        subprocess.run(["mkfs.ext4", "-q", "-F", raw], check=True)
        self.safe = bytearray(raw.read_bytes())
        raw.unlink()
        self.now, self.pending, self.lock, self.n = bytearray(self.safe), [], threading.Lock(), 0
        self.door = socket.socket(socket.AF_UNIX)
        path.unlink(missing_ok=True)
        self.door.bind(str(path)), self.door.listen(4)
        threading.Thread(target=self.serve, daemon=True).start()

    def cut(self):
        """The power goes: gives how many of the blocks not yet safe were lost, and of how many."""
        with self.lock:
            self.n += 1  # a machine from before the cut writes no more
            lost = 0
            for at, data in self.pending:
                for i in range(0, len(data), 4096):
                    if self.d.random() < .5:
                        x = data[i:i + 4096]
                        self.safe[at + i:at + i + len(x)] = x
                    else:
                        lost += 1
            total = sum((len(x) + 4095) // 4096 for _, x in self.pending)
            assert len(self.safe) == SIZE
            self.now, self.pending = bytearray(self.safe), []
            return lost, total

    def serve(self):
        while True:
            try:
                c, _ = self.door.accept()
            except OSError:
                return
            threading.Thread(target=self.client, args=(c, self.n), daemon=True).start()

    def client(self, c, n):
        f = c.makefile("rb")

        def exact(k):
            if len(b := f.read(k)) != k:
                raise EOFError
            return b
        try:
            c.sendall(b"NBDMAGICIHAVEOPT" + struct.pack(">H", 1)), exact(4)
            while True:
                _, opt, k = struct.unpack(">QII", exact(16))
                data = exact(k)
                flags = 1 | 4 | 8  # it can flush, and write through
                if opt == 1:
                    c.sendall(struct.pack(">QH", SIZE, flags) + bytes(124))
                    break
                say = lambda kind, b=b"": c.sendall(struct.pack(">QIII", 0x3E889045565A9, opt, kind, len(b)) + b)
                if opt in (6, 7):
                    say(3, struct.pack(">HQH", 0, SIZE, flags)), say(1)
                    if opt == 7:
                        break
                else:
                    say(0x80000001)
            while True:
                _, flags, kind, handle, at, k = struct.unpack(">IHHQQI", exact(28))
                data = exact(k) if kind == 1 else b""
                out = b""
                with self.lock:
                    if n != self.n:
                        return
                    if kind == 0:
                        out = bytes(self.now[at:at + k])
                    elif kind == 1:
                        self.now[at:at + k] = data
                        if flags & 1:  # safe at once: what waits from before for the same place is never laid over it
                            self.safe[at:at + k] = data
                            for a, x in self.pending:
                                if (b := max(a, at)) < (e := min(a + len(x), at + k)):
                                    x[b - a:e - a] = data[b - at:e - at]
                        else:
                            self.pending.append((at, bytearray(data)))
                if kind == 2:
                    return
                if kind == 3:
                    with self.lock:
                        asked = len(self.pending)
                    time.sleep(FLUSH)
                    with self.lock:
                        if n != self.n:
                            return
                        for a, x in self.pending[:asked]:
                            self.safe[a:a + len(x)] = x
                        del self.pending[:asked]
                c.sendall(struct.pack(">IIQ", 0x67446698, 0, handle) + out)
        except (OSError, EOFError, struct.error):
            pass
        finally:
            c.close()

    def stop(self):
        self.door.close()
        self.path.unlink(missing_ok=True)


# stand-ins for the two programs of the system that the updater calls. As with the real ones, the new version is laid out beside the old one, but becomes the one that starts
# only when the computer is shut down in order (ostree-finalize-staged.service)
BOOTC = """#!/usr/bin/bash
if [ "$1" = status ]; then
    entry() { [ -s "$1" ] && echo "{\\"ostree\\": {\\"checksum\\": \\"$(cat "$1")\\"}}" || echo null; }
    echo "{\\"status\\": {\\"staged\\": $(entry /run/staged), \\"booted\\": $(entry /data/version), \\"rollback\\": null}}"; exit
fi
dd if=/dev/zero of=/data/laying bs=1M count=20 status=none; sleep 2; sync /data/laying; rm /data/laying
echo 1.1 >/run/staged
"""
SYSTEMCTL = """#!/usr/bin/bash
case "$*" in
    *start*ovdj-update-install*) setsid /work/ovdj-update install >/dev/ttyS0 2>&1 & ;;
    reboot) sleep 1; cp /run/staged /data/laid.new; sync /data/laid.new; mv /data/laid.new /data/laid; sync; sleep .5; echo b >/proc/sysrq-trigger ;;
esac
"""

INIT = """#!/usr/bin/bash
export PATH=/usr/bin:/usr/sbin:/bin
mount -t proc p /proc; mount -t sysfs s /sys; mount -t devtmpfs d /dev; exec </dev/null >/dev/ttyS0 2>&1
for m in MODULES; do insmod /$m.ko; done
mount -t 9p -o trans=virtio,version=9p2000.L,ro,msize=262144 usr /usr
mount -t 9p -o trans=virtio,version=9p2000.L,ro,msize=262144 work /work
mount -t tmpfs t /tmp; mount -t tmpfs r /run
mount -t ext4 /dev/vda /data || { echo "the disk cannot be mounted"; read -t 1000 </dev/ttyS0; }
ip link set lo up; ip link set eth0 up; ip addr add 10.0.2.15/24 dev eth0
bash /work/start.sh
echo "start.sh ended"; sleep 100000
"""
# what the kit's services do at a start, without systemd: the update's state, then the engine
START = """
export HOME=/data/home XDG_CONFIG_HOME=/data/home/config PATH=/work/bin:/usr/bin:/usr/sbin
export OVDJ_KIT_SOCKET=/run/ovdj-kit.sock; touch $OVDJ_KIT_SOCKET
export OVDJ_UPDATE_DIR=/data/update OVDJ_UPDATE_KEYS=/work/keys OVDJ_KIT_VERSION=/data/version OVDJ_UPDATE_STATE=/run/ovdj-update.json OVDJ_KIT_PORT=5270 OVDJ_UPDATE_STEP=0.3
tail -n 1 /data/careless 2>/dev/null >/run/before; rm -f /data/careless
mkdir -p /data/home/config /data/ovdj /data/home/scripts
[ -e /data/version ] || { echo 1.0 >/data/version; sync; }
# the bootloader: a system that was laid down whole is the one that starts
if [ -e /data/laid ]; then mv /data/laid /data/version; sync /data; fi
echo "BOOT version $(cat /data/version)"
[ ! -e /work/update ] || /work/ovdj-update start
# what the test asks for, once
( last=; while sleep .1; do c=$(cat /work/go 2>/dev/null); [ "$c" = "$last" ] || { last=$c; [ -z "$c" ] || { echo "RUN $c"; bash -c "$c"; echo "RAN $?"; }; }; done ) &
# a program that does not ask for its file to be safe: what a cut does to such a one
( n=0; while sleep .2; do n=$((n + 1)); echo $n >>/data/careless; echo $n >/run/careless; done ) &
/work/engine --config /work/default.toml --media /work/media --data /data/ovdj --scripts /data/home/scripts --listen 127.0.0.1:5270 --ws 127.0.0.1:5271 &
python3 /work/relay.py
"""
RELAY = """
import socket, threading, http.server, functools
def pipe(a, b):
    try:
        while x := a.recv(65536): b.sendall(x)
    except OSError: pass
    for s in a, b:
        try: s.shutdown(2)
        except OSError: pass
class Files(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_): pass
def files(): http.server.ThreadingHTTPServer(("0.0.0.0", 6001), functools.partial(Files, directory="/")).serve_forever()
threading.Thread(target=files, daemon=True).start()
door = socket.create_server(("0.0.0.0", 6000))
while True:
    a, _ = door.accept()
    try: b = socket.create_connection(("127.0.0.1", 5270))
    except OSError: a.close(); continue
    for x in (a, b), (b, a): threading.Thread(target=pipe, args=x, daemon=True).start()
"""


class Machine:
    """`tcp` is the engine's port, and `files` one with the machine's own files, over HTTP."""

    def __init__(self, folder, exe, seed):
        self.dir, self.proc, self.log = folder, None, folder / "console.log"
        shutil.rmtree(folder, ignore_errors=True)
        (folder / "work/bin").mkdir(parents=True), (folder / "work/keys").mkdir()
        make_music(folder / "work/media")
        shutil.copy(exe, folder / "work/engine")
        shutil.copy(ROOT / "packaging/kit/image/files/usr/libexec/ovdj/ovdj-update", folder / "work/ovdj-update")
        (folder / "work/default.toml").write_text('[[channel]]\nid = 1\nname = "Music"\noutput = "default"\n')
        for x, text in ("bootc", BOOTC), ("systemctl", SYSTEMCTL):
            (folder / "work/bin" / x).write_text(text), (folder / "work/bin" / x).chmod(0o755)
        (folder / "work/start.sh").write_text(START), (folder / "work/relay.py").write_text(RELAY)
        self.initrd()
        self.tcp, self.files, self.ws = free_port(), free_port(), None
        self.disk = Disk(folder / "disk", seed)

    def update(self):
        """Version 1.1, signed, as a kit gets it."""
        w = self.dir / "work"
        openssl = lambda *a: subprocess.run(["openssl", *map(str, a)], check=True, capture_output=True)
        openssl("genpkey", "-algorithm", "ed25519", "-out", self.dir / "key"), openssl("pkey", "-in", self.dir / "key", "-pubout", "-out", w / "keys/release.pem")
        (self.dir / "oci/blobs").mkdir(parents=True), (self.dir / "oci/index.json").write_text("{}"), (self.dir / "oci/blobs/a").write_bytes(random.randbytes(8 << 20))
        subprocess.run([sys.executable, ROOT / "packaging/kit/image/make-update.py", "--channel", "release", "--key", self.dir / "key", "--version", "1.1", "--arch", os.uname().machine,
                        self.dir / "oci", w / "u.ovdj-update"], check=True)
        (w / "update").write_text("")

    def initrd(self):
        r = self.dir / "initrd"
        for d in ("proc", "sys", "dev", "usr/bin", "work", "tmp", "run", "data", "etc"):
            (r / d).mkdir(parents=True)
        for link, to in (("bin", "usr/bin"), ("sbin", "usr/bin"), ("lib64", "usr/lib64"), ("lib", "usr/lib")):
            (r / link).symlink_to(to)
        shutil.copy("/etc/ld.so.cache", r / "etc"), (r / "etc/passwd").write_text("root:x:0:0:root:/data/home:/bin/bash\n")
        for x in ("bash", "mount", "insmod"):
            real = shutil.which(x)
            shutil.copy(real, r / "usr/bin" / x), (r / "usr/bin" / x).chmod(0o755)
            for l in subprocess.run(["ldd", real], capture_output=True, text=True).stdout.split():
                if l.startswith("/"):
                    to = r / "usr/lib64" / os.path.basename(l)
                    to.parent.mkdir(exist_ok=True)
                    shutil.copy(l, to)
        for m in MODULES:
            (r / (os.path.basename(m) + ".ko")).write_bytes(lzma.decompress((KERNEL / "kernel" / (m + ".ko.xz")).read_bytes()))
        (r / "init").write_text(INIT.replace("MODULES", " ".join(os.path.basename(m) for m in MODULES))), (r / "init").chmod(0o755)
        subprocess.run("find . | cpio -o -H newc -R 0:0 --quiet > ../initrd.cpio", shell=True, cwd=r, check=True)

    def start(self, wait=40):
        share = lambda what, tag: ["-virtfs", f"local,path={what},mount_tag={tag},security_model=none,readonly=on,multidevs=remap"]
        with open(self.log, "a") as log:
            self.proc = subprocess.Popen(
                ["qemu-system-x86_64", "-M", "q35", "-enable-kvm", "-cpu", "host", "-m", "768", "-smp", "2", "-nographic", "-monitor", "none", "-kernel", KERNEL / "vmlinuz", "-initrd", self.dir / "initrd.cpio",
                 "-append", "console=ttyS0 quiet panic=1 rdinit=/init", *share("/usr", "usr"), *share(self.dir / "work", "work"),
                 "-blockdev", f"driver=nbd,node-name=disk,server.type=unix,server.path={self.disk.path},cache.direct=on", "-device", "virtio-blk-pci,drive=disk,write-cache=on",
                 "-nic", f"user,model=virtio-net-pci,restrict=on,hostfwd=tcp:127.0.0.1:{self.tcp}-:6000,hostfwd=tcp:127.0.0.1:{self.files}-:6001"],
                stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        return self.wait(wait)

    def wait(self, most=40):
        """Until the engine in it answers."""
        end = time.monotonic() + most
        while time.monotonic() < end and self.proc.poll() is None:
            try:
                with socket.create_connection(("127.0.0.1", self.tcp), 2) as s:
                    s.settimeout(2), s.sendall(b"HELLO 0.1 test\r\n")
                    if s.recv(100).startswith(b"201 HELLO"):
                        return self
            except OSError:
                pass
            time.sleep(.1)
        raise Broken("no start", f"the machine's engine does not answer in {most} s: {self.tail()}")

    def file(self, path):
        """A file in the machine, or None."""
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{self.files}{path}", timeout=5) as f:
                return f.read().decode(errors="replace")
        except OSError:
            return None

    def run(self, line):
        (self.dir / "work/go.new").write_text(line)
        (self.dir / "work/go.new").rename(self.dir / "work/go")

    def cut(self):
        r = self.disk.cut()  # first: a flush that is under way does not get to its end
        self.proc.kill(), self.proc.wait()
        (self.dir / "work/go").unlink(missing_ok=True)
        return r

    def tail(self, n=2500):
        return self.log.read_text(errors="replace")[-n:]

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.kill(), self.proc.wait()
        self.disk.stop()
        shutil.rmtree(self.dir, ignore_errors=True)
