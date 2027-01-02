#!/usr/bin/python3
"""Tests what empties the kit (#666), with another root folder, a stand-in for the engine and stand-ins for the commands that change a system.
packaging/kit/image/test-empty.sh does it on the image itself. Requirements: RP-227."""

import json, os, pathlib, socketserver, subprocess, sys, tempfile, threading, unittest

HERE = pathlib.Path(__file__).resolve().parent
EMPTY = HERE / "image/files/usr/libexec/ovdj/ovdj-empty"
TEMPLATE = HERE / "image/ovdj-kit.txt"
SECRET = "hemligt-7"
REPORT = {"name": "spelningar 2026-12-30.csv", "text": "Datum;Titel\r\n2026-12-30;Mål\r\n", "plays": 1}

# whose places these are: see the list in #666
PERSONAL = """etc/ovdj-kit/own-updates.pem var/home/ovdj/.local/share/ovdj/ovcp-screens.json var/home/ovdj/.local/share/ovdj/ovcp-play-log.txt var/home/ovdj/.local/share/ovdj/spotify/web-login.json var/home/ovdj/.local/share/ovdj/spotify/kept-login.json
    var/home/ovdj/.local/share/ovdj/sessions/a.ovcp.json var/home/ovdj/Music/a.mp3 var/home/admin/.bash_history var/roothome/.bash_history
    etc/NetworkManager/system-connections/ovdj-own.nmconnection etc/NetworkManager/system-connections/ovdj-venue.nmconnection etc/NetworkManager/system-connections/other.nmconnection
    var/lib/NetworkManager/internal-1-wlan0.lease var/log/journal/1/system.journal var/lib/ovdj-update/state.json var/lib/ovdj-update/images/1/a var/lib/ovdj-kit/ready
    var/tmp/a var/lib/systemd/coredump/core.1 etc/shadow- etc/passwd- etc/ssh/ssh_host_ed25519_key etc/modprobe.d/ovdj-kit.conf""".split()
STAY = ["etc/machine-id", "etc/fstab", "etc/ssh/sshd_config", "var/lib/other/a", "usr/bin/a"]


class Engine(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True

    class RequestHandlerClass(socketserver.StreamRequestHandler):
        def handle(self):
            for line in self.rfile:
                word = line.decode().split()
                if word[0] == "HELLO":
                    self.wfile.write(b"201 HELLO OK\r\n{}\r\n101 STATE\r\n{}\r\n")
                elif word[2:] == ["PLAYLOG", "EXPORT"]:
                    self.wfile.write(f"RES {word[1]} 201 PLAYLOG OK\r\n{json.dumps(self.server.report)}\r\n".encode())


class Empty(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.t = pathlib.Path(d.name)
        self.root, self.bin, self.log, self.card = self.t / "root", self.t / "bin", self.t / "log", self.t / "card"
        for p in (self.bin, self.card, self.root / "run", self.root / "var/lib"):
            p.mkdir(parents=True)
        self.log.write_text("")
        for c in ("mount", "umount", "systemctl", "userdel", "fstrim", "lsblk", "findmnt", "ostree"):
            self.fake(c, "")
        self.fake("blkid", "echo ntfs")
        self.fake("runuser", 'shift 3; exec "$@"')
        # mount -t TYPE -o OPTIONS DEVICE FOLDER: a stick is a folder here, and its files come and go with it
        self.fake("mount", '[ "$1" != -t ] || { cp -a "$5/." "$6"; echo "$5" >"$6.is"; }')
        self.fake("umount", '[ ! -f "$1.is" ] || { cp -a "$1/." "$(cat "$1.is")"; rm -r "$1"/* "$1.is"; }')
        self.env = os.environ | {"OVDJ_KIT_ROOT": str(self.root), "OVDJ_KIT_CARD": str(TEMPLATE), "OVDJ_CARD": str(self.card), "OVDJ_EMPTY_WAIT": "0",
            "OVDJ_KIT_PORT": "1", "PATH": f"{self.bin}:{os.environ['PATH']}"}
        self.told, self.mark = self.root / "run/ovdj-empty", self.root / "var/lib/ovdj-kit-empty"

    def fake(self, name, does):
        (self.bin / name).write_text(f'#!/bin/sh\necho "{name} $*" >>{self.log}\n{does}\n')
        (self.bin / name).chmod(0o755)

    def run_it(self, word):
        return subprocess.run([sys.executable, EMPTY, word], env=self.env, capture_output=True, text=True)

    def engine(self, report=REPORT):
        e = Engine(("127.0.0.1", 0), Engine.RequestHandlerClass)
        e.report = report
        threading.Thread(target=e.serve_forever, daemon=True).start()
        self.addCleanup(e.server_close)
        self.addCleanup(e.shutdown)
        self.env["OVDJ_KIT_PORT"] = str(e.server_address[1])

    def stick(self, name="A"):
        at = self.root / f"dev/sd{name}1"
        at.mkdir(parents=True)
        (at / "a song").touch()
        (self.root / "run/ovdj-usb").mkdir(exist_ok=True)
        # where its songs are. Somebody who got in as the engine's user has changed the way there (#973)
        self.elsewhere = self.t / "elsewhere"
        self.elsewhere.mkdir(exist_ok=True)
        (self.root / f"run/ovdj-usb/sd{name}1").write_text(str(self.elsewhere))
        return at

    def full(self):
        for name in PERSONAL + STAY:
            p = self.root / name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(SECRET)
        (self.root / "etc/passwd").write_text("root:x:0:0:root:/root:/bin/bash\navahi:x:70:70::/:/sbin/nologin\novdj:x:1000:1000::/home/ovdj:/bin/bash\nadmin:x:1001:1001::/home/admin:/bin/bash\nnobody:x:65534:65534::/:/sbin/nologin\n")
        (self.root / "var/home/ovdj/link").symlink_to(self.root / "usr/bin/a")
        (self.card / "config.txt").write_text("dtparam=spi=on")
        (self.card / "ovdj-label.txt").write_text(f"Password: {SECRET}")
        (self.card / "ovdj-label.txt.new").write_text(SECRET)
        (self.card / "ovdj-kit.txt").write_text(f"country = NO\nname = Rink\npassword = {SECRET}\nupdates = nightly\n")
        (self.root / "etc/shadow").write_text(SECRET)
        self.mark.write_text("")

    def is_empty(self):
        self.assertEqual([p for p in PERSONAL if (self.root / p).exists()], [])
        self.assertEqual([p for p in STAY if (self.root / p).read_text() != SECRET], [])
        self.assertEqual([p for p in self.card.iterdir() if SECRET in p.read_text()], [])
        self.assertEqual((self.card / "ovdj-kit.txt").read_bytes(), TEMPLATE.read_bytes().replace(b"\n", b"\r\n"), "as on a new card")
        self.assertEqual((self.card / "config.txt").read_text(), "dtparam=spi=on")
        self.assertEqual({l.split()[1] for l in self.log.read_text().splitlines() if l.startswith("userdel")}, {"ovdj", "admin"})
        self.assertFalse(self.mark.exists() or self.told.exists())

    # --- begin

    def test_the_play_log_is_on_the_stick_before_anything_is_deleted(self):
        self.engine()
        at = self.stick()
        (at / REPORT["name"]).write_text("an older one")
        self.assertEqual(self.run_it("begin").returncode, 0)
        self.assertEqual((at / "spelningar 2026-12-30 2.csv").read_bytes().decode(), REPORT["text"])
        self.assertEqual((at / REPORT["name"]).read_text(), "an older one")
        log = self.log.read_text().splitlines()
        own = log[1].split()[-1]
        self.assertEqual(log, [f"blkid -p -o value -s TYPE {at}", f"mount -t ntfs3 -o ro,nosuid,nodev,noexec {at} {own}", f"mount -o remount,rw {own}", f"mount -o remount,ro {own}", f"umount {own}", "systemctl --no-block reboot"])
        self.assertEqual(os.path.dirname(own), str(self.root / "run"))
        self.assertEqual((os.path.exists(own), os.listdir(self.elsewhere)), (False, []), "nothing is written where its songs are said to be")
        self.assertTrue(self.mark.exists())
        self.assertEqual(self.told.read_text(), "working\n")

    def test_nothing_is_deleted_when_no_stick_takes_it(self):
        self.engine()
        self.stick()
        self.fake("mount", "exit 1")
        out = self.run_it("begin")
        self.assertEqual((out.returncode, self.told.read_text(), self.mark.exists()), (1, "nolog\n", False), out)
        self.assertNotIn("reboot", self.log.read_text())

    def test_another_stick_takes_it(self):
        self.engine()
        first, second = self.stick("A"), self.stick("B")
        mount = (self.bin / "mount").read_text().splitlines()[2]
        self.fake("mount", f'case "$*" in *{first}*) exit 1 ;; esac\n{mount}')
        self.assertEqual(self.run_it("begin").returncode, 0)
        self.assertEqual(sorted(p.name for p in second.iterdir()), ["a song", REPORT["name"]])
        self.assertEqual(os.listdir(first), ["a song"])

    def test_without_a_stick_or_with_nothing_played(self):
        self.engine(REPORT | {"plays": 0})
        self.assertEqual(self.run_it("begin").returncode, 0)
        self.assertTrue(self.mark.exists())
        self.mark.unlink()
        at = self.stick()
        self.assertEqual(self.run_it("begin").returncode, 0)
        self.assertEqual((self.mark.exists(), os.listdir(at)), (True, ["a song"]))

    def test_an_engine_that_does_not_run_leaves_the_log_as_it_is_kept(self):
        at = self.stick()
        kept = self.root / "home/ovdj/.local/share/ovdj/ovcp-play-log.txt"
        kept.parent.mkdir(parents=True)
        kept.write_text("a log")
        self.assertEqual(self.run_it("begin").returncode, 0)
        self.assertEqual((at / kept.name).read_text(), "a log")
        self.assertIn(f"runuser -u ovdj -- head -c 100000001 {kept}", self.log.read_text(), "as that user: there may be a link to what only root may read")

    def test_a_log_without_an_end_is_not_saved(self):
        at = self.stick()
        kept = self.root / "home/ovdj/.local/share/ovdj/ovcp-play-log.txt"
        kept.parent.mkdir(parents=True)
        kept.symlink_to("/dev/zero")
        out = subprocess.run(["bash", "-c", f"ulimit -v 2000000; exec {sys.executable} {EMPTY} begin"], env=self.env, capture_output=True, text=True)
        self.assertEqual((out.returncode, self.told.read_text(), self.mark.exists(), os.listdir(at)), (1, "nolog\n", False, ["a song"]), out)
        self.assertIn("has no end", out.stdout)

    def test_a_stick_that_cannot_be_unmounted_keeps_its_files(self):
        self.engine()
        at = self.stick()
        self.fake("umount", "exit 32")
        self.assertEqual(self.run_it("begin").returncode, 0)
        own = [p for p in (self.root / "run").iterdir() if p.name.startswith("ovdj-empty-") and p.is_dir()]
        self.assertEqual(sorted(os.listdir(own[0])), ["a song", REPORT["name"]])

    # --- now

    def test_everything_personal_is_gone_and_the_rest_stays(self):
        self.full()
        out = self.run_it("now")
        self.assertEqual((out.returncode, "the kit is empty" in out.stdout), (0, True), out)
        self.is_empty()

    def test_what_is_deleted_is_written_over_first(self):
        self.full()
        # as userdel does it: another file in its place
        self.fake("userdel", f"echo new >{self.root}/etc/shadow+; mv {self.root}/etc/shadow+ {self.root}/etc/shadow")
        kept = {p: open(self.root / p, "rb") for p in PERSONAL + ["etc/shadow", "usr/bin/a"]} | {"label": open(self.card / "ovdj-label.txt", "rb")}
        self.assertEqual(self.run_it("now").returncode, 0)
        self.assertEqual([p for p, f in kept.items() if any(f.read())], ["var/home/ovdj/Music/a.mp3", "usr/bin/a"], "but for songs, and what a link leads to")
        for f in kept.values():
            f.close()

    def test_a_power_cut_at_any_step_is_no_end(self):
        code = EMPTY.read_text()
        for cut in ("files()", "users()", "plain(at)", "os.sync()"):
            with self.subTest(cut):
                self.setUp()
                self.full()
                # the power goes after the first thing that this step deletes, or before the last
                broken = code.replace("def delete(path):", "gone = []\ndef delete(path):\n    if gone: os._exit(9)\n    gone.append(1)", 1) if cut == "files()" else \
                    code.replace(f"def {cut}:", f"def {cut}:\n    os._exit(9)", 1) if f"def {cut}:" in code else code.replace(f"    {cut}\n", "    os._exit(9)\n", 1)
                self.assertNotEqual(broken, code)
                half = self.t / "half"
                half.write_text(broken)
                self.assertEqual(subprocess.run([sys.executable, half, "now"], env=self.env, capture_output=True).returncode, 9)
                self.assertTrue(self.mark.exists(), "the next start goes on")
                self.log.write_text("")
                self.assertEqual(self.run_it("now").returncode, 0)
                self.is_empty()

    def test_what_cannot_be_deleted_is_said_and_the_rest_is_deleted(self):
        self.full()
        self.fake("userdel", "echo no >&2; exit 1")
        self.assertEqual(self.run_it("now").returncode, 0)
        self.assertEqual(self.told.read_text(), "notall\n")
        self.assertFalse((self.card / "ovdj-label.txt").exists() or (self.root / PERSONAL[0]).exists() or self.mark.exists())

    def now_with(self, faults):
        """Runs it with another os.unlink: root may delete everything, and CI is root."""
        prelude = "import errno, os\nreal = os.unlink\ndef unlink(path, *a, **k):\n    name = os.path.basename(path)\n" + faults + "    real(path, *a, **k)\nos.unlink = os.remove = unlink\n"
        half = self.t / "faulty"
        half.write_text(prelude + EMPTY.read_text())
        out = subprocess.run([sys.executable, half, "now"], env=self.env, capture_output=True, text=True)
        self.assertEqual(out.returncode, 0, out)
        return out

    def test_one_file_that_cannot_be_deleted_stops_nothing_else(self):
        # first, in the middle and last of what goes, and on the card
        for stuck in ("var/home/ovdj/Music/stuck", "var/log/stuck", "var/log/journal/1/stuck", "etc/ssh/ssh_host_stuck", "etc/passwd-", "ovdj-kit-stuck.txt"):
            with self.subTest(stuck):
                self.setUp()
                self.full()
                at = (self.card if stuck.startswith("ovdj") else self.root) / stuck
                at.write_text(SECRET)
                out = self.now_with(f"    if name == {os.path.basename(stuck)!r}: raise OSError(errno.EBUSY, os.strerror(errno.EBUSY), path)\n")
                self.assertFalse(any(at.read_bytes()) and "Music" not in stuck, "it is written over")
                self.assertEqual([p for p in PERSONAL if p != stuck and (self.root / p).exists()], [], "with ready gone, it sets itself up")
                self.assertEqual((self.card / "ovdj-kit.txt").read_bytes(), TEMPLATE.read_bytes().replace(b"\n", b"\r\n"))
                self.assertFalse((self.card / "ovdj-label.txt").exists() or self.mark.exists())
                self.assertEqual(self.told.read_text(), "notall\n")
                self.assertIn(os.path.basename(stuck), out.stdout, "the log says which")

    def test_a_setup_file_that_cannot_be_deleted_does_not_keep_the_free_space(self):
        """What was written there before the first start may be anywhere in it (#762). With the card itself, and a disk that is soon full."""
        for stuck in ("ovdj-label.txt", ""):
            with self.subTest(stuck):
                self.setUp()
                self.full()
                del self.env["OVDJ_CARD"]
                self.fake("findmnt", "echo /dev/vda3")
                self.fake("lsblk", 'case "$*" in *PKNAME*) echo vda ;; *) echo "/dev/vda2 c12a7328-f81f-11d2-ba4b-00a0c93ec93b" ;; esac')
                self.fake("ostree", 'echo "* default aaa.0"')
                # the files come and go with the card
                self.fake("mount", f'case "$*" in *umask*) cp -a {self.card}/. "$4" ;; esac')
                self.fake("umount", f'rm -r {self.card}; cp -a "$1" {self.card}; rm -r "$1"/*')
                code = EMPTY.read_text()
                full = code.replace("            while f.write(bytes(1 << 20)):\n                pass\n", "            print('zeros on the card', flush=True)\n            raise OSError(errno.ENOSPC, 'full')\n")
                self.assertNotEqual(full, code)
                half = self.t / "faulty"
                half.write_text(f"import errno, os\nreal = os.unlink\ndef unlink(path, *a, **k):\n    if os.path.basename(path) == {stuck!r}: raise OSError(errno.EBUSY, 'busy', path)\n    real(path, *a, **k)\nos.unlink = os.remove = unlink\n" + full)
                out = subprocess.run([sys.executable, half, "now"], env=self.env, capture_output=True, text=True)
                self.assertEqual(out.returncode, 0, out)
                self.assertIn("zeros on the card", out.stdout)
                self.assertEqual(len([l for l in self.log.read_text().splitlines() if l.startswith("fstrim ") and "/var" not in l.replace(str(self.root / "run"), "")]), 1, "the card is told what is free")
                self.assertEqual(self.told.read_text() if self.told.exists() else "", "notall\n" if stuck else "")
                self.assertEqual("ovdj-label.txt: busy" in out.stdout, bool(stuck), out.stdout)
                self.assertEqual((self.card / "ovdj-kit.txt").read_bytes(), TEMPLATE.read_bytes().replace(b"\n", b"\r\n"))

    def test_a_file_that_goes_by_itself_is_deleted(self):
        self.full()
        for name in ("var/log/goes", "var/log/journal/1/goes"):
            (self.root / name).write_text(SECRET)
        self.now_with("    if name == 'goes': real(path, *a, **k)\n")
        self.is_empty()

    def test_a_folder_that_cannot_be_read_stops_nothing_else(self):
        self.full()
        half = self.t / "faulty"
        half.write_text("import os\nreal = os.scandir\ndef scandir(path='.'):\n    if str(path).endswith('/var/log'): raise OSError(5, 'Input/output error', path)\n    return real(path)\nos.scandir = scandir\n" + EMPTY.read_text())
        subprocess.run([sys.executable, half, "now"], env=self.env, capture_output=True, check=True)
        self.assertEqual([p for p in PERSONAL if (self.root / p).exists()], ["var/log/journal/1/system.journal"])
        self.assertEqual(self.told.read_text(), "notall\n")

    def test_one_user_that_cannot_be_deleted_stops_nothing_else(self):
        self.full()
        self.fake("userdel", '[ "$1" != ovdj ] || { echo busy >&2; exit 8; }')
        self.assertIn("busy", self.run_it("now").stdout)
        self.assertIn("userdel admin", self.log.read_text())
        self.assertEqual([p for p in PERSONAL if (self.root / p).exists()], [])
        self.assertEqual(self.told.read_text(), "notall\n")

    def test_the_version_to_go_back_to_goes_and_the_one_that_runs_stays(self):
        self.full()
        del self.env["OVDJ_CARD"]
        state = self.t / "status"
        state.write_text("  default bbb.0 (staged)\n    origin: <unknown origin type>\n* default aaa.0\n    Version: 1\n    origin: <unknown origin type>\n  default 999.0 (rollback)\n    origin: <unknown origin type>\n")
        # undeploy N takes the Nth away, as ostree does
        self.fake("ostree", f"""case "$2" in status) cat {state} ;; undeploy)
            awk -v n=$3 '/^[* ] [^ ]/ {{ i++ }} i - 1 != n' {state} >{state}.new && mv {state}.new {state} ;; esac""")
        self.fake("findmnt", "echo /dev/vda3")
        self.fake("lsblk", 'case "$*" in *PKNAME*) echo vda ;; *) printf "/dev/vda\\n/dev/vda1 21686148-6449-6e6f-744e-656564454649\\n/dev/vda2 c12a7328-f81f-11d2-ba4b-00a0c93ec93b\\n/dev/vda3 0fc63daf\\n" ;; esac')
        self.fake("mount", 'case "$*" in *umask*) exit 1 ;; esac')  # no card here
        out = self.run_it("now")
        self.assertEqual([l for l in state.read_text().splitlines() if l[2:3] != " "], ["* default aaa.0"], out)
        self.assertIn("mount -o umask=0077 /dev/vda2 ", self.log.read_text())
        self.assertEqual(self.told.read_text(), "notall\n")


if __name__ == "__main__":
    unittest.main()
