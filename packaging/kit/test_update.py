#!/usr/bin/python3
"""Tests the kit's updates (#490) with keys of their own, a stand-in for the engine and for bootc. Requirements: RP-196 to RP-198."""

import io, json, os, pathlib, resource, socketserver, subprocess, sys, tarfile, tempfile, threading, time, unittest

KIT = pathlib.Path(__file__).resolve().parent / "image"
UPDATE = KIT / "files/usr/libexec/ovdj/ovdj-update"
RELEASE = KIT.parents[1] / "release.py"


class Engine(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True
    says = "quiet"

    class RequestHandlerClass(socketserver.StreamRequestHandler):
        def handle(self):
            # as the real one does it (bench/hardening/attacks.py asks that one): the JSON is on a line of its own
            for line in self.rfile:
                if line.startswith(b"HELLO"):
                    self.wfile.write(b"201 HELLO OK\r\n{}\r\n")
                elif line == b"UPDATE\r\n":
                    says = self.server.says
                    if says == "nothing":
                        time.sleep(30)
                    body = json.dumps({"quiet": says == "quiet"}).encode()
                    self.wfile.write(b"501 UPDATE FAILED\r\n" if says == "no" else b"201 UPDATE OK\r\n" + body + b"\r\n")
                else:
                    self.wfile.write(b"400 ERROR\r\n")

    def __init__(self):
        super().__init__(("127.0.0.1", 0), self.RequestHandlerClass)
        threading.Thread(target=self.serve_forever, daemon=True).start()


# As the real one (bootc 1.17, crates/lib/src/cli.rs): it does nothing, and says that all is well, when it is asked for the very source that the system
# which runs, or the one that is staged, came from. What it lays down is only staged: it is on the disk when the computer was shut down in order
BOOTC = """#!/usr/bin/python3
import json, os, sys
T = %r
def of(f): return open(T + f).read() if os.path.exists(T + f) else None
if sys.argv[1] == "status":
    entry = lambda c: c and {"ostree": {"stateroot": "default", "checksum": "sum of " + c, "deploySerial": 0}}
    print(of("/status") or json.dumps({"apiVersion": "org.containers.bootc/v1", "kind": "BootcHost", "status": {
        "staged": entry(of("/staged")), "booted": entry(of("/booted") or "the card"), "rollback": entry(of("/rollback"))}}))
    sys.exit()
open(T + "/log", "a").write(f"bootc {' '.join(sys.argv[1:])}\\n")
if os.path.exists(T + "/bootc-fails"): sys.exit(1)
if os.path.exists(T + "/meanwhile"): os.remove(of("/meanwhile"))
if not os.path.exists(sys.argv[-1] + "/index.json"): sys.exit("no image there")
# each source that was ever used is a file in ostree's tree of names
os.makedirs(os.path.dirname(T + "/refs" + sys.argv[-1]), exist_ok=True)
open(T + "/refs" + sys.argv[-1], "w").close()
if sys.argv[-1] != (of("/staged") or of("/booted")):
    open(T + "/staged", "w").write(sys.argv[-1])
"""


class Updates(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.t = pathlib.Path(t.name)
        for d in ("keys", "bin", "oci/blobs/sha256"):
            (self.t / d).mkdir(parents=True)
        for k in ("right", "wrong", "night"):
            subprocess.run(["openssl", "genpkey", "-algorithm", "ed25519", "-out", self.t / k], check=True, capture_output=True)
        for k, channel in (("right", "release"), ("night", "nightly")):
            subprocess.run(["openssl", "pkey", "-in", self.t / k, "-pubout", "-out", self.t / f"keys/{channel}.pem"], check=True)
        (self.t / "oci/index.json").write_text("{}")
        (self.t / "oci/blobs/sha256/abc").write_bytes(os.urandom(3_000_000))
        self.runs("1.0")
        self.engine = Engine()
        self.addCleanup(self.engine.server_close)
        self.addCleanup(self.engine.shutdown)
        (self.t / "bin/bootc").write_text(BOOTC % str(self.t))
        (self.t / "bin/systemctl").write_text(f'#!/bin/sh\necho "systemctl $*" >>"{self.t}/log"\n')
        # never the computer's own. As the real one says it: a system that is only staged is the first, and it tells what it deleted
        (self.t / "bin/ostree").write_text(f"""#!/bin/sh
case "$2" in status) [ ! -e "{self.t}/staged" ] || printf "  default bbb.0 (staged)\\n    origin: <unknown origin type>\\n"; printf "* default aaa.0\\n    Version: 1\\n" ;;
    undeploy) echo "ostree undeploy $3" >>"{self.t}/log"; [ "$3" != 0 ] || rm "{self.t}/staged"; echo "Deleted deployment bbb.0" ;; esac
""")
        for c in ("bootc", "systemctl", "ostree"):
            (self.t / "bin" / c).chmod(0o755)
        self.env = os.environ | {"OVDJ_UPDATE_DIR": str(self.t / "var"), "OVDJ_UPDATE_KEYS": str(self.t / "keys"), "OVDJ_UPDATE_OWN": str(self.t / "etc/own.pem"), "OVDJ_KIT_SOURCE": str(self.t / "source"), "OVDJ_UPDATE_STATE": str(self.t / "told"), "OVDJ_KIT_VERSION": str(self.t / "version"),
            "OVDJ_KIT_PORT": str(self.engine.server_address[1]), "OVDJ_UPDATE_STEP": "0.05", "PATH": f"{self.t}/bin:{os.environ['PATH']}"}

    def runs(self, version):
        (self.t / "version").write_text(version + "\n")

    def make(self, version="1.1", key="right", arch=os.uname().machine, channel="release", commit="abc"):
        out = self.t / (f"{version}-{key}-{channel}.ovdj-update" if key else f"{version}.unsigned")
        signed = ["--key", self.t / key] if key else []
        subprocess.run([KIT / "make-update.py", "--channel", channel, *signed, "--version", version, "--arch", arch, "--commit", commit, self.t / "oci", out], check=True)
        return out

    def nightly(self, version="1.0.0.20270101"):
        return self.make(version, "night", channel="nightly")

    def do(self, *args, **more):
        return subprocess.run([sys.executable, UPDATE, *map(str, args)], env=self.env, capture_output=True, text=True, **more)

    def state(self):
        return json.loads(self.do("state").stdout)

    def refused(self, why, *args):
        r = self.do("take", *args)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn(f"no: {why}\n", r.stderr)

    def log(self):
        return (self.t / "log").read_text() if (self.t / "log").exists() else ""

    def changed(self, change):
        """An update with something else done to its files, in their order."""
        old, new = self.make(), self.t / "changed.ovdj-update"
        with tarfile.open(old) as a, tarfile.open(new, "w") as b:
            for i, data in change([(m, a.extractfile(m).read()) for m in a]):
                i.size = len(data)
                b.addfile(i, io.BytesIO(data) if i.isreg() else None)
        return new

    def test_one_signed_with_the_key_is_taken_from_a_file_and_from_a_stream(self):
        r = self.do("take", self.make())
        self.assertEqual((r.returncode, r.stdout), (0, "1.1\n"), r.stderr)
        self.assertEqual((self.state()["state"], self.state()["version"], self.state()["running"]), ("ready", "1.1", "1.0"))
        told = json.loads((self.t / "told").read_text())
        self.assertLess(time.time() - told.pop("at"), 60)
        self.assertEqual(told, {"state": "ready", "version": "1.1", "from": "1.0", "by": "screen", "running": "1.0", "arch": os.uname().machine})
        self.assertEqual((self.t / "var/images/1.1/blobs/sha256/abc").read_bytes(), (self.t / "oci/blobs/sha256/abc").read_bytes())
        with open(self.make("1.2"), "rb") as f:
            self.assertEqual(self.do("take", "-", stdin=f).stdout, "1.2\n")

    def test_another_key_or_none_is_refused(self):
        self.refused("signature", self.make(key="wrong"))
        self.refused("signature", self.make(key=None))
        self.refused("signature", self.changed(lambda fs: [(i, b"" if i.name == "manifest.sig" else d) for i, d in fs]))
        self.refused("signature", self.changed(lambda fs: [(i, d.replace(b"version 1.1", b"version 1.9") if i.name == "manifest" else d) for i, d in fs]))
        self.assertFalse((self.t / "var/images").exists())
        self.assertEqual((self.state()["state"], self.state()["why"]), ("refused", "signature"))

    def test_what_the_signed_list_does_not_say_is_refused(self):
        def extra(name, kind=tarfile.REGTYPE):
            i = tarfile.TarInfo(name)
            i.type, i.linkname = kind, "/etc"
            return lambda fs: [*fs, (i, b"" if kind != tarfile.REGTYPE else b"x")]
        self.refused("damaged", self.changed(lambda fs: [(i, bytes([d[0] ^ 1]) + d[1:] if i.name.endswith("abc") else d) for i, d in fs]))
        self.refused("damaged", self.changed(lambda fs: fs[:-1]))
        self.refused("damaged", self.changed(extra("../../outside")))
        self.refused("damaged", self.changed(extra("link", tarfile.SYMTYPE)))
        self.refused("damaged", self.changed(lambda fs: fs[2:]))
        cut = self.t / "cut.ovdj-update"
        cut.write_bytes(self.make().read_bytes()[:1_500_000])
        self.refused("damaged", cut)
        cut.write_text("not an update")
        self.refused("damaged", cut)
        self.assertFalse((self.t / "var/images").exists())

    def test_an_older_version_only_when_asked_for(self):
        self.refused("older", self.make("0.9"))
        self.refused("same", self.make("1.0.0"))
        self.refused("arch", self.make(arch="riscv64"))
        self.runs("1.9")
        self.assertEqual(self.do("take", self.make("1.10")).returncode, 0)
        self.assertEqual(self.do("take", "--back", self.make("0.9")).returncode, 0)

    def test_a_bad_one_does_not_take_the_place_of_one_that_is_ready(self):
        self.do("take", self.make())
        self.refused("signature", self.make("1.2", key="wrong"))
        self.assertEqual((self.state()["state"], self.state()["version"]), ("ready", "1.1"))

    def test_it_waits_while_something_plays(self):
        self.do("take", self.make())
        self.engine.says = "plays"
        p = subprocess.Popen([sys.executable, UPDATE, "install"], env=self.env)
        time.sleep(1)
        self.assertEqual((self.state()["state"], self.log()), ("waiting", ""))
        self.engine.says = "quiet"
        self.assertEqual(p.wait(10), 0)
        self.assertEqual(self.log(), f"bootc switch --transport oci {self.t}/var/images/1.1\nsystemctl reboot\n")

    def test_an_engine_that_is_gone_holds_nothing_up(self):
        self.do("take", self.make())
        self.engine.shutdown()
        self.engine.server_close()
        self.assertEqual(self.do("install", timeout=20).returncode, 0)
        self.assertIn("reboot", self.log())

    def test_an_answer_that_is_late_or_not_understood_is_not_silence(self):
        self.do("take", self.make())
        for says in ("no", "nothing"):
            self.engine.says = says
            p = subprocess.Popen([sys.executable, UPDATE, "install"], env=self.env)
            time.sleep(7 if says == "nothing" else 2)
            self.assertEqual((p.poll(), self.log()), (None, ""), says)
            p.kill()
            p.wait()
            self.assertEqual(self.state()["state"], "ready")

    def test_a_nightly_build_only_where_they_are_followed(self):
        self.refused("nightly", self.nightly())
        self.assertEqual(self.do("follow").stdout, "release\n")
        self.assertEqual(self.do("follow", "nightly").stdout, "nightly\n")
        self.assertEqual(self.do("take", self.nightly()).returncode, 0)
        # a kit that follows them takes a release as well
        self.assertEqual(self.do("take", self.make()).returncode, 0)
        self.assertNotEqual(self.do("follow", "weekly").returncode, 0)

    def test_no_key_signs_for_the_other(self):
        for follows in ("release", "nightly"):
            self.do("follow", follows)
            self.refused("signature", self.make(key="night", channel="release"))
            self.refused("signature", self.make(key="right", channel="nightly"))
        (self.t / "keys/release.pem").rename(self.t / "keys/other.pem")
        self.refused("signature", self.make())

    def test_a_key_of_ones_own(self):
        """Beside ours, not in its place, and for what says that it is of that key only (#991)."""
        mine = lambda **m: self.make("1.0.5", "wrong", channel="own", **m)
        subprocess.run(["openssl", "pkey", "-in", self.t / "wrong", "-pubout", "-out", self.t / "wrong.pub"], check=True)
        subprocess.run(["openssl", "genpkey", "-algorithm", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-out", self.t / "ec"], check=True, capture_output=True)
        subprocess.run(["openssl", "pkey", "-in", self.t / "ec", "-pubout", "-out", self.t / "ec.pub"], check=True)
        self.refused("signature", mine())
        self.assertEqual(self.do("own").stdout, "none\n")
        for file, why in (("wrong", "private half"), ("ec.pub", "Ed25519"), ("version", "Ed25519"), ("nothing", "No such file")):
            r = self.do("own", self.t / file)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn(why, r.stderr)
        self.assertEqual(self.do("own").stdout, "none\n")
        is_ = "".join((self.t / "wrong.pub").read_text().splitlines()[1:-1]) + "\n"
        self.assertEqual((self.do("own", self.t / "wrong.pub").stdout, self.do("own").stdout), (is_, is_))
        self.refused("signature", self.make(key="wrong"))
        self.refused("signature", self.make(key="right", channel="own"))
        self.assertEqual(self.do("take", mine()).returncode, 0)
        self.assertEqual(self.do("take", self.make()).returncode, 0)
        # one that waits is dropped when the key is taken away, or is another
        subprocess.run(["openssl", "pkey", "-in", self.t / "night", "-pubout", "-out", self.t / "other.pub"], check=True)
        for other in (self.t / "other.pub", "off"):
            self.assertEqual(self.do("own", self.t / "wrong.pub").returncode, 0)
            self.assertEqual(self.do("take", mine()).returncode, 0)
            self.assertEqual(self.do("own", other).returncode, 0)
            self.assertNotEqual(self.do("install").returncode, 0)
            self.assertEqual((self.state()["state"], self.state()["why"], self.log()), ("refused", "signature", ""))
            self.refused("signature", mine())
        # and is installed with the key that it was signed with
        self.assertEqual((self.do("own", self.t / "wrong.pub").returncode, self.do("take", mine()).returncode, self.do("install").returncode), (0, 0, 0))
        self.assertIn("bootc switch", self.log())

    def test_it_is_dropped_also_when_it_is_laid_down_already(self):
        subprocess.run(["openssl", "pkey", "-in", self.t / "wrong", "-pubout", "-out", self.t / "wrong.pub"], check=True)
        self.do("own", self.t / "wrong.pub")
        self.do("follow", "nightly")
        for make, why, file in ((lambda: self.make(key="wrong", channel="own"), "signature", "etc/own.pem"), (self.nightly, "nightly", "var/follow-nightly")):
            self.assertTrue((self.t / file).exists())
            (self.t / "meanwhile").write_text(str(self.t / file))
            self.assertEqual(self.do("take", make()).returncode, 0)
            self.assertNotEqual(self.do("install").returncode, 0)
            self.assertEqual((self.state()["state"], self.state()["why"]), ("refused", why))
            self.assertEqual([l.split(" --")[0] for l in self.log().splitlines()], ["bootc switch", "ostree undeploy 0"])
            self.assertFalse((self.t / "staged").exists())
            (self.t / "log").unlink()
        # what was laid down goes with the key, or with the nightly builds, before a restart can take it: nobody waits for `install`
        for make, turn, off, says in ((lambda: self.make(key="wrong", channel="own"), ("own", self.t / "wrong.pub"), ("own", "off"), "none\n"), (self.nightly, ("follow", "nightly"), ("follow", "release"), "release\n")):
            self.assertEqual((self.do(*turn).returncode, self.do("take", make()).returncode), (0, 0))
            (self.t / "staged").write_text("cut short")
            self.do(*turn)
            self.assertTrue((self.t / "staged").exists(), "still wanted")
            self.assertEqual(self.do(*off).stdout, says, "and nothing else: ovdj-kit reads it")
            self.assertFalse((self.t / "staged").exists())
            # and `install` takes it away too, when that could not
            (self.t / "staged").write_text("cut short")
            self.assertNotEqual(self.do("install").returncode, 0)
            self.assertFalse((self.t / "staged").exists())
        # nor does it stay when somebody says Not now, or when another update takes its place
        self.do(*turn)
        for then in (("later",), ("take", self.make())):
            self.assertEqual(self.do("take", make()).returncode, 0)
            (self.t / "staged").write_text("laid down")
            self.assertEqual(self.do(*then).returncode, 0)
            self.assertFalse((self.t / "staged").exists(), then)
        # another update is left alone
        self.do(*turn)
        self.assertEqual(self.do("take", self.make()).returncode, 0)
        (self.t / "staged").write_text("ours")
        self.do(*off)
        self.assertTrue((self.t / "staged").exists())

    def test_it_tells_where_its_source_is(self):
        told = lambda: (self.do("state"), json.loads((self.t / "told").read_text()).get("source"))[1]
        self.assertIsNone(told())
        for text, says in (("https://example.org/tree/v1.0\n", "https://example.org/tree/v1.0"), ("\n", None), ("javascript:alert(1)\n", None), ("https://a b\n", None), ("https://" + "a" * 300, None)):
            (self.t / "source").write_text(text)
            self.assertEqual(told(), says)

    def test_a_nightly_build_that_waits_is_dropped_when_they_are_no_longer_followed(self):
        self.do("follow", "nightly")
        self.do("take", self.nightly())
        self.engine.says = "plays"
        p = subprocess.Popen([sys.executable, UPDATE, "install"], env=self.env, stderr=subprocess.DEVNULL)
        time.sleep(1)
        self.assertEqual(self.do("follow", "release").stdout, "release\n")
        self.engine.says = "quiet"
        self.assertNotEqual(p.wait(10), 0)
        self.assertEqual((self.state()["state"], self.state()["why"], self.log()), ("refused", "nightly", ""))

    def test_a_screen_that_stops_sending_sent_nothing_wrong(self):
        data = self.make().read_bytes()
        for n in (100, 1_500_000):
            self.assertIn("no: cut", self.do("take", "-", stdin=self.part(data[:n])).stderr)
            self.assertEqual((self.state()["state"], (self.t / "var/images").exists()), ("none", False))
        self.assertEqual(self.do("take", "-", stdin=self.part(data)).returncode, 0)

    def part(self, data):
        f = tempfile.TemporaryFile()
        self.addCleanup(f.close)
        f.write(data)
        f.seek(0)
        return f

    def test_not_now(self):
        self.assertIn("no: nothing", self.do("later").stderr)
        self.do("take", self.make())
        self.engine.says = "plays"
        p = subprocess.Popen([sys.executable, UPDATE, "install"], env=self.env)
        time.sleep(1)
        # as systemd stops it, on a screen's word
        p.terminate()
        p.wait()
        self.assertEqual(self.do("later").returncode, 0)
        self.assertEqual(self.state()["state"], "ready")
        self.do("start")
        self.assertEqual(self.log(), "")
        self.engine.says = "quiet"
        self.assertEqual(self.do("install").returncode, 0)

    def test_a_power_cut(self):
        # while it waits for the song: it goes on by itself at the next start, and a screen may ask for it too
        self.do("take", self.make())
        self.do("start")
        self.assertEqual(self.log(), "")
        self.engine.says = "plays"
        p = subprocess.Popen([sys.executable, UPDATE, "install"], env=self.env)
        time.sleep(1)
        self.assertEqual(self.state()["state"], "waiting")
        p.kill()
        p.wait()
        self.assertEqual(self.state()["state"], "ready")
        self.do("start")
        self.assertEqual(self.log(), "systemctl start --no-block ovdj-update-install.service\n")
        self.engine.says = "quiet"
        self.assertEqual(self.do("install").returncode, 0)
        self.assertIn("reboot", self.log())
        # while it was unpacked: there is nothing whole to go on with
        f = self.t / "var/state.json"
        f.write_text(json.dumps(json.loads(f.read_text()) | {"state": "checking"}))
        (self.t / "var/images").mkdir(exist_ok=True)
        self.do("start")
        self.assertEqual((self.state()["state"], (self.t / "var/images").exists()), ("none", False))
        self.assertEqual(self.do("take", self.make()).returncode, 0)

    def test_a_file_that_is_no_update_takes_neither_time_nor_memory(self):
        pipe, big = self.t / "pipe.ovdj-update", self.t / "big.ovdj-update"
        os.mkfifo(pipe)
        for kind, name in ((tarfile.XHDTYPE, "x"), (tarfile.GNUTYPE_LONGNAME, "x"), (tarfile.REGTYPE, "manifest")):
            i = tarfile.TarInfo(name)
            i.type, i.size = kind, 3 << 30
            with open(big, "wb") as f:
                f.write(i.tobuf(tarfile.USTAR_FORMAT))
                f.truncate((3 << 30) + 512)
            for file in (pipe, big):
                r = self.do("take", file, timeout=10, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_AS, (200 << 20,) * 2))
                self.assertIn("no: damaged\n", r.stderr)

    def slot(self):
        """Where a stick is put in, with these files on it and no others."""
        def put(*files):
            for f in (self.t / "stick").iterdir():
                f.unlink()
            for f in files:
                f.rename(self.t / "stick" / f.name)
            return self.do("stick", "/dev/stick")
        (self.t / "stick").mkdir()
        (self.t / "bin/mount").write_text(f'#!/bin/sh\nfor at; do :; done; cp -a "{self.t}/stick/." "$at"\n')
        # busy with its songs: another kind than its own is refused
        (self.t / "bin/mount").write_text((self.t / "bin/mount").read_text().replace("#!/bin/sh\n", '#!/bin/sh\n[ "$1 $2" = "-t ntfs3" ] || exit 32\n'))
        (self.t / "bin/umount").write_text("#!/bin/sh\n")
        (self.t / "bin/blkid").write_text("#!/bin/sh\necho ntfs\n")
        for c in ("mount", "umount", "blkid"):
            (self.t / "bin" / c).chmod(0o755)
        return put

    def test_the_stick(self):
        put = self.slot()
        self.assertEqual((put().returncode, self.log()), (0, ""))
        # one for others does not hide the one for this kit
        self.assertEqual(put(self.nightly("1.9.0.1"), self.make("1.8", arch="riscv64"), self.make("1.2"), self.make()).returncode, 0)
        self.assertEqual((self.state()["state"], self.state()["version"]), ("restarting", "1.2"))
        self.assertEqual(self.state()["by"], "stick")
        self.runs("1.2")
        n = self.log()
        self.assertEqual((put(self.make("1.2")).returncode, self.log()), (0, n))
        self.assertIn("no: nightly", put(self.nightly("1.9.0.1")).stderr)

    def test_a_stick_that_somebody_said_not_now_to(self):
        put = self.slot()
        def waits(*how):
            self.engine.says = "plays"
            p = subprocess.Popen([sys.executable, UPDATE, *how], env=self.env)
            for _ in range(300):
                if json.loads((self.t / "told").read_text() if (self.t / "told").exists() else "{}").get("state") == "waiting":
                    return p
                time.sleep(0.1)
            self.fail("it does not wait for the song")
        def no():
            """The stick is in, a song plays, and somebody presses Not now."""
            p = waits("stick", "/dev/stick")
            p.terminate()
            p.wait()
            self.assertEqual(self.do("later").returncode, 0)
            self.engine.says = "quiet"
        put()
        first, second = self.make(), self.make("1.2")
        first.rename(self.t / "stick" / first.name)
        no()
        # the next start, with the stick left in: nothing, and it is there for whoever asks (#889)
        for _ in range(2):
            self.do("start")
            self.assertIn("no: not-now", self.do("stick", "/dev/stick").stderr)
            self.assertEqual((self.state()["state"], self.state()["version"], self.log()), ("ready", "1.1", ""))
        # a no to the next one too is no yes to the first
        second.rename(self.t / "stick" / second.name)
        no()
        self.assertEqual(self.state()["version"], "1.2")
        (self.t / "stick" / second.name).unlink()
        self.assertIn("no: not-now", self.do("stick", "/dev/stick").stderr)
        self.assertEqual((self.state()["version"], self.log()), ("1.2", ""))
        # a device asks for it, and it waits for a song; a power cut then is no no
        p = waits("install")
        p.kill()
        p.wait()
        self.engine.says = "quiet"
        self.do("start")
        self.assertIn("ovdj-update-install.service", self.log())
        self.assertEqual(self.do("install").returncode, 0)
        self.assertEqual(self.state()["state"], "restarting")
        self.runs("1.2")
        # and a newer one is installed with nobody asking, as ever
        self.assertEqual(put(self.make("1.3")).returncode, 0)
        self.assertEqual((self.state()["state"], self.state()["version"]), ("restarting", "1.3"))

    def test_a_no_is_kept_when_another_update_comes_to_nothing(self):
        put = self.slot()
        self.do("take", self.make())
        self.do("later")
        self.assertIn("no: same", self.do("take", self.make("1.0")).stderr)
        # a device that stops half way
        subprocess.run([sys.executable, UPDATE, "take", "-"], env=self.env, input=self.make("1.2").read_bytes()[:200_000], capture_output=True)
        self.assertEqual(self.state()["state"], "none")
        # it is there again for whoever asks, and no more than that
        self.assertIn("no: not-now", put(self.make()).stderr)
        self.assertEqual((self.state()["state"], self.state()["version"], self.log()), ("ready", "1.1", ""))
        self.assertEqual(self.do("install").returncode, 0)
        self.assertEqual(self.state()["state"], "restarting")

    def release(self, *args, answer=""):
        return subprocess.run([sys.executable, RELEASE, *map(str, args)], env=self.env | {"OVDJ_RELEASE_REPO": str(self.t / "repo")}, input=answer, capture_output=True, text=True)

    def test_a_release_is_signed_by_hand(self):
        git = lambda *a: subprocess.run(["git", "-C", self.t / "repo", "-c", "user.name=a", "-c", "user.email=a@b", *a], check=True, capture_output=True, text=True).stdout.strip()
        (self.t / "repo").mkdir()
        git("init")
        git("commit", "--allow-empty", "-m", "a")
        git("-c", "tag.gpgSign=false", "tag", "v1.1")
        built = git("rev-parse", "HEAD")
        sign = lambda file, key="right", answer="1.1\n": self.release("sign", "--key", self.t / key, file, answer=answer)
        self.assertIn("built from abc", sign(self.make(key=None)).stderr)
        self.assertIn("not a release", sign(self.make("1.1.0.5", key=None, channel="nightly", commit=built)).stderr)
        file = self.make(key=None, commit=built)
        self.assertIn("not signed", sign(file, answer="yes\n").stderr)
        self.assertIn("not the key", sign(file, "wrong").stderr)
        self.refused("signature", file)
        r = sign(file)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("release 1.1 for", r.stdout)
        self.assertFalse(file.exists())
        self.assertEqual(self.do("take", file.with_suffix(".ovdj-update")).stdout, "1.1\n")
        # changed after it was built
        file = self.make(key=None, commit=built)
        file.write_bytes(file.read_bytes()[:-20000] + b"y" * 20000)
        self.assertIn("damaged", sign(file).stderr)
        self.assertTrue(file.exists())

    def test_the_nightly_key_goes_to_github_and_nowhere_else(self):
        (self.t / "bin/gh").write_text(f'#!/bin/sh\necho "gh $*" >>"{self.t}/log"\ncat >"{self.t}/night"\n[ ! -e "{self.t}/gh-fails" ]\n')
        (self.t / "bin/gh").chmod(0o755)
        public = self.t / "keys/nightly.pem"
        public.unlink()
        (self.t / "gh-fails").touch()
        self.assertIn("only an admin", self.release("nightly-key").stderr)
        self.assertFalse(public.exists())
        (self.t / "gh-fails").unlink()
        r = self.release("nightly-key")
        self.assertEqual((r.returncode, self.log().splitlines()[-1]), (0, "gh secret set NIGHTLY_UPDATE_KEY"), r.stderr)
        self.assertNotIn("PRIVATE", r.stdout + r.stderr)
        self.do("follow", "nightly")
        self.assertEqual(self.do("take", self.nightly()).returncode, 0)

    def test_a_file_is_checked_on_any_computer(self):
        r = self.do("check", self.make(arch="riscv64"))
        self.assertEqual((r.returncode, r.stdout), (0, "release 1.1 for riscv64: whole, and signed with the release key\n"))
        self.assertIn("no: signature", self.do("check", self.make(key="wrong")).stderr)
        self.assertFalse((self.t / "var").exists())

    def restarted(self, laid=True, works=None):
        """As after a restart: another boot than the one that was written down. `laid`: the shutdown came as far as to lay the new version down;
        `works`: it is the one that runs now, else the kit went back."""
        staged = self.t / "staged"
        if laid:
            staged.rename(self.t / ("booted" if works else "rollback"))
        else:
            staged.unlink()
        if works:
            self.runs(works)
        f = self.t / "var/state.json"
        f.write_text(json.dumps(json.loads(f.read_text()) | {"boot": "before"}))

    def test_what_became_of_it(self):
        self.do("take", self.make())
        self.do("install")
        self.assertEqual(self.state()["state"], "restarting")
        self.restarted()
        self.assertEqual((self.state()["state"], self.state()["version"]), ("back", "1.1"))
        # the stick may still be in: not again by itself, and again when a person asks
        self.refused("failed-before", "--unasked", self.make())
        self.assertEqual(self.state()["state"], "back", "the stick that is still in does not hide what became of it")
        self.refused("signature", self.make("1.2", key="wrong"))
        self.assertEqual((self.state()["state"], self.state()["why"]), ("refused", "signature"), "nor does that hide why the next one is not taken")
        self.assertEqual(self.do("take", self.make()).returncode, 0)
        self.do("install")
        self.restarted(works="1.1")
        self.assertEqual((self.state()["state"], self.state()["from"]), ("updated", "1.0"))

    def test_a_kit_is_updated_again_and_again(self):
        # bootc does nothing when it is asked for the source that the running system came from
        old = pathlib.Path(f"{self.t}/refs{self.t}/var/image")  # from an updater that had one place for all
        old.parent.mkdir(parents=True)
        old.touch()
        for v in ("1.1", "1.2", "1.3"):
            self.do("take", self.make(v))
            self.assertEqual(self.do("install").returncode, 0)
            self.assertEqual((self.t / "staged").read_text(), f"{self.t}/var/images/{v}")
            self.restarted(works=v)
            self.do("start")
            self.assertEqual((self.state()["state"], self.state()["version"]), ("updated", v))
            self.assertFalse((self.t / "var/images").exists(), "a gigabyte that is of no more use")

    def test_nothing_restarts_when_nothing_was_laid_beside_it(self):
        self.do("take", self.make())
        (self.t / "booted").write_text(f"{self.t}/var/images/1.1")
        self.assertIn("no: install", self.do("install").stderr)
        self.assertNotIn("reboot", self.log())
        self.assertEqual((self.state()["state"], self.state()["why"]), ("refused", "install"))

    def test_a_power_cut_before_the_new_version_was_laid_down(self):
        again = "systemctl start --no-block ovdj-update-install.service\n"
        self.do("take", self.make())
        self.do("install")
        self.restarted(laid=False)
        self.do("start")
        self.assertEqual((self.state()["state"], self.log().endswith(again)), ("ready", True), "it was never tried: it goes on by itself")
        self.assertEqual(self.do("install").returncode, 0)
        self.restarted(works="1.1")
        self.do("start")
        self.assertEqual(self.state()["state"], "updated")

    def test_one_that_can_never_be_laid_down_does_not_restart_the_kit_for_ever(self):
        self.do("take", self.make())
        self.do("install")
        self.restarted(laid=False)
        self.do("start")
        self.do("install")
        self.restarted(laid=False)
        n = self.log()
        self.do("start")
        self.assertEqual((self.state()["state"], self.log(), (self.t / "var/images").exists()), ("back", n, False))
        self.refused("failed-before", "--unasked", self.make())

    def test_one_that_was_tried_is_not_tried_again_by_itself(self):
        self.do("take", self.make())
        self.do("install")
        self.restarted()
        n = self.log()
        self.do("start")
        self.assertEqual((self.state()["state"], self.log(), (self.t / "var/images").exists()), ("back", n, False))
        # nor when nobody can say whether it was
        self.do("take", self.make("1.2"))
        self.do("install")
        self.restarted(laid=False)
        (self.t / "status").write_text("?")
        n = self.log()
        self.do("start")
        self.assertEqual((self.state()["state"], self.log()), ("back", n))

    def test_what_is_written_is_on_the_disk_before_it_is_told(self):
        # the names too: a file that is safe in a folder that is not is gone after a power cut
        spy = """if True:
            import os, runpy, sys
            fsync, rename = os.fsync, os.rename
            def safe(fd): print("safe", os.readlink(f"/proc/self/fd/{fd}"), file=sys.stderr); fsync(fd)
            def name(a, b): print("name", b, file=sys.stderr); rename(a, b)
            os.fsync, os.rename, sys.argv = safe, name, sys.argv[1:]
            runpy.run_path(sys.argv[0], run_name="__main__")"""
        r = subprocess.run([sys.executable, "-c", spy, UPDATE, "take", self.make()], env=self.env, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        lines, var = r.stderr.splitlines(), f"{self.t}/var"
        named = [i for i, l in enumerate(lines) if l == f"name {var}/state.json"]
        synced = lambda path: [i for i, l in enumerate(lines) if l == f"safe {path}"]
        self.assertEqual(len(named), 2)
        for i in named:
            self.assertIn(i + 1, synced(var))
        for path in ("", "/index.json", "/blobs", "/blobs/sha256", "/blobs/sha256/abc"):
            self.assertTrue(any(i < named[1] for i in synced(f"{var}/images/1.1{path}")), path)

    def test_one_that_cannot_be_laid_down_restarts_nothing(self):
        self.do("take", self.make())
        (self.t / "bootc-fails").touch()
        self.assertIn("no: install", self.do("install").stderr)
        self.assertNotIn("reboot", self.log())
        self.assertEqual((self.state()["state"], self.state()["why"]), ("refused", "install"))

    def test_nothing_to_install(self):
        self.assertIn("no: nothing", self.do("install").stderr)
        self.assertEqual(self.state()["state"], "none")


if __name__ == "__main__":
    unittest.main()
