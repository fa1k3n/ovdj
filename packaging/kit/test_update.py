#!/usr/bin/python3
"""Tests the kit's updates (#490) with keys of their own, a stand-in for the engine and for bootc. Requirements: RP-196 to RP-198."""

import io, json, os, pathlib, socketserver, subprocess, sys, tarfile, tempfile, threading, time, unittest

KIT = pathlib.Path(__file__).resolve().parent / "image"
UPDATE = KIT / "files/usr/libexec/ovdj/ovdj-update"


class Engine(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True
    quiet = True

    class RequestHandlerClass(socketserver.StreamRequestHandler):
        def handle(self):
            for line in self.rfile:
                if line.startswith(b"HELLO"):
                    self.wfile.write(b"201 HELLO OK\r\n")
                elif line.strip() == b"1 UPDATE":
                    self.wfile.write(b"EVT something\r\nRES 1 200 " + json.dumps({"quiet": self.server.quiet}).encode() + b"\r\n")

    def __init__(self):
        super().__init__(("127.0.0.1", 0), self.RequestHandlerClass)
        threading.Thread(target=self.serve_forever, daemon=True).start()


class Updates(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.t = pathlib.Path(t.name)
        for d in ("keys", "bin", "oci/blobs/sha256"):
            (self.t / d).mkdir(parents=True)
        for k in ("right", "wrong"):
            subprocess.run(["openssl", "genpkey", "-algorithm", "ed25519", "-out", self.t / k], check=True, capture_output=True)
        subprocess.run(["openssl", "pkey", "-in", self.t / "right", "-pubout", "-out", self.t / "keys/test.pem"], check=True)
        (self.t / "oci/index.json").write_text("{}")
        (self.t / "oci/blobs/sha256/abc").write_bytes(os.urandom(3_000_000))
        self.runs("1.0")
        self.engine = Engine()
        self.addCleanup(self.engine.server_close)
        self.addCleanup(self.engine.shutdown)
        for c in ("bootc", "systemctl"):
            (self.t / "bin" / c).write_text(f'#!/bin/sh\necho "{c} $*" >>"{self.t}/log"\n[ ! -e "{self.t}/{c}-fails" ]\n')
            (self.t / "bin" / c).chmod(0o755)
        self.env = os.environ | {"OVDJ_UPDATE_DIR": str(self.t / "var"), "OVDJ_UPDATE_KEYS": str(self.t / "keys"), "OVDJ_UPDATE_STATE": str(self.t / "told"), "OVDJ_KIT_VERSION": str(self.t / "version"),
            "OVDJ_KIT_PORT": str(self.engine.server_address[1]), "OVDJ_UPDATE_STEP": "0.05", "PATH": f"{self.t}/bin:{os.environ['PATH']}"}

    def runs(self, version):
        (self.t / "version").write_text(version + "\n")

    def make(self, version="1.1", key="right", arch=os.uname().machine):
        out = self.t / f"{version}-{key}.ovdj-update"
        subprocess.run([KIT / "make-update.py", "--key", self.t / key, "--version", version, "--arch", arch, self.t / "oci", out], check=True)
        return out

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
        self.assertEqual(json.loads((self.t / "told").read_text()), {"state": "ready", "version": "1.1", "from": "1.0", "running": "1.0"})
        self.assertEqual((self.t / "var/image/blobs/sha256/abc").read_bytes(), (self.t / "oci/blobs/sha256/abc").read_bytes())
        with open(self.make("1.2"), "rb") as f:
            self.assertEqual(self.do("take", "-", stdin=f).stdout, "1.2\n")

    def test_another_key_or_none_is_refused(self):
        self.refused("signature", self.make(key="wrong"))
        self.refused("signature", self.changed(lambda fs: [(i, b"" if i.name == "manifest.sig" else d) for i, d in fs]))
        self.refused("signature", self.changed(lambda fs: [(i, d.replace(b"version 1.1", b"version 1.9") if i.name == "manifest" else d) for i, d in fs]))
        self.assertFalse((self.t / "var/image").exists())
        self.assertEqual((self.state()["state"], self.state()["why"]), ("refused", "signature"))

    def test_what_the_signed_list_does_not_say_is_refused(self):
        def extra(name, kind=tarfile.REGTYPE):
            i = tarfile.TarInfo(name)
            i.type, i.linkname = kind, "/etc"
            return lambda fs: [*fs, (i, b"" if kind != tarfile.REGTYPE else b"x")]
        self.refused("damaged", self.changed(lambda fs: [(i, b"y" + d[1:] if i.name.endswith("abc") else d) for i, d in fs]))
        self.refused("damaged", self.changed(lambda fs: fs[:-1]))
        self.refused("damaged", self.changed(extra("../../outside")))
        self.refused("damaged", self.changed(extra("link", tarfile.SYMTYPE)))
        self.refused("damaged", self.changed(lambda fs: fs[2:]))
        cut = self.t / "cut.ovdj-update"
        cut.write_bytes(self.make().read_bytes()[:1_500_000])
        self.refused("damaged", cut)
        cut.write_text("not an update")
        self.refused("damaged", cut)
        self.assertFalse((self.t / "var/image").exists())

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
        self.engine.quiet = False
        p = subprocess.Popen([sys.executable, UPDATE, "install"], env=self.env)
        time.sleep(1)
        self.assertEqual((self.state()["state"], self.log()), ("waiting", ""))
        self.engine.quiet = True
        self.assertEqual(p.wait(10), 0)
        self.assertEqual(self.log(), f"bootc switch --transport oci {self.t}/var/image\nsystemctl reboot\n")

    def test_an_engine_that_is_gone_holds_nothing_up(self):
        self.do("take", self.make())
        self.engine.shutdown()
        self.engine.server_close()
        self.assertEqual(self.do("install", timeout=20).returncode, 0)
        self.assertIn("reboot", self.log())

    def restarted(self):
        """As after a restart: another boot than the one that was written down."""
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
        self.assertEqual(self.do("take", self.make()).returncode, 0)
        self.do("install")
        self.runs("1.1")
        self.assertEqual((self.state()["state"], self.state()["from"]), ("updated", "1.0"))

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
