"""Robot Framework keywords for a portable kit (#490): the kit's own programs (packaging/kit/ovdj-kit and ovdj-update) for the real
ovdj-engine, in a folder of their own, with stand-ins for what changes a computer (systemctl, bootc, nmcli); and a GitHub with a release.

The signatures are a stand-in too, as the CI's computer has no openssl: the real ones are tested by packaging/kit/test_update.py."""

import http.server
import json
import os
import socket
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

from robot.api.deco import keyword, library
from robot.libraries.BuiltIn import BuiltIn

KIT = Path(__file__).resolve().parents[4] / "packaging/kit"
UPDATE = KIT / "image/files/usr/libexec/ovdj/ovdj-update"
ARCH = os.uname().machine

SYSTEMCTL = """#!/bin/sh
echo "$*" >>"$KIT_AT/log"
case "$*" in
    *start*update-install*) "$OVDJ_UPDATE" install >>"$KIT_AT/install.log" 2>&1 </dev/null & echo $! >"$KIT_AT/pid" ;;
    stop*) kill "$(cat "$KIT_AT/pid")" 2>/dev/null; sleep .3; "$OVDJ_UPDATE" state >/dev/null ;;
esac
"""

# `pkeyutl -sign -inkey KEY … -in FILE`, and `-verify … -sigfile SIG`: whoever has the key's text can sign
OPENSSL = """#!/usr/bin/python3
import hashlib, sys
a = sys.argv
read = lambda word: open(a[a.index(word) + 1], "rb").read()
sig = hashlib.sha512(read("-inkey") + read("-in")).digest()
if "-sign" in a:
    sys.stdout.buffer.write(sig)
else:
    sys.exit(read("-sigfile") != sig)
"""


# NetworkManager: which network is on is a word in a file, and a join takes a moment
NMCLI = """#!/bin/sh
case "$*" in
    *"show --active") cat "$KIT_AT/active" ;;
    *"up OV DJ venue") sleep 3; grep -q "^psk=wrong" "$KIT_AT/root/etc/NetworkManager/system-connections/ovdj-venue.nmconnection" && exit 1; echo "OV DJ venue:activated" >"$KIT_AT/active" ;;
    *"up OV DJ kit") echo "OV DJ kit:activated" >"$KIT_AT/active" ;;
    *"wifi list --rescan yes") printf '88:WPA2:Norrvik Arena\\n50::Guest\\n' ;;
    *"IP4.ADDRESS connection show OV DJ venue") echo 192.168.7.31/24 ;;
esac
"""


# The box's user, whose sound it is (#736): what is run as that one is only written down, and fails when it is told to
RUNUSER = """#!/bin/sh
echo "$*" >>"$KIT_AT/sound.log"
[ ! -e "$KIT_AT/no-sound" ]
"""
ID = """#!/bin/sh
[ "$*" = "-u ovdj" ] && echo 1001 || exec /usr/bin/id "$@"
"""


@library(scope="SUITE", auto_keywords=False)
class KitStandIn:
    def __init__(self):
        self.t = None
        self.web = self.sock = None

    def _run(self, *args, **more):
        return subprocess.run([str(a) for a in args], check=True, env=self.env, capture_output=True, text=True, **more)

    @keyword
    def make_a_kit(self, version="1.0", as_it_came=False):
        """Before the server's and the client's start: they find the kit, and GitHub, by their environment. `as_it_came`: nobody has chosen its network (#641)."""
        self.t = Path(tempfile.mkdtemp(prefix="ovdj-kit-robot-"))
        for d in ("keys", "bin", "oci/blobs", "root/run", "root/etc/NetworkManager/system-connections"):
            (self.t / d).mkdir(parents=True)
        for name, text in (("systemctl", SYSTEMCTL), ("bootc", "#!/bin/sh\n"), ("nmcli", NMCLI), ("iw", "#!/bin/sh\n"), ("runuser", RUNUSER), ("id", ID), ("openssl", OPENSSL)):
            (self.t / "bin" / name).write_text(text)
            (self.t / "bin" / name).chmod(0o755)
        (self.t / "root/etc/NetworkManager/system-connections/ovdj-own.nmconnection").write_text("[wifi]\nssid=OV DJ\n\n[wifi-security]\npsk=abcdefgh23\n")
        for d in ("ovdj-kit", "modprobe.d"):
            (self.t / "root/etc" / d).mkdir()
        (self.t / "root/etc/modprobe.d/ovdj-kit.conf").write_text("options cfg80211 ieee80211_regdom=SE\n")
        if as_it_came:
            (self.t / "root/etc/ovdj-kit/as-it-came").touch()
        (self.t / "active").write_text("OV DJ kit:activated\n")
        (self.t / "version").write_text(version + "\n")
        ours = {"OVDJ_LEVEL_STATE": self.t / "root/etc/ovdj-kit/level", "OVDJ_NETWORK_STATE": self.t / "root/run/ovdj-network", "OVDJ_KIT_SOCKET": self.t / "sock", "OVDJ_UPDATE_STATE": self.t / "told", "XDG_DATA_HOME": self.t / "data"}
        os.environ |= {k: str(v) for k, v in ours.items()}
        self.env = os.environ | {"KIT_AT": str(self.t), "OVDJ_KIT_ROOT": str(self.t / "root"), "OVDJ_KIT_SHARE": str(KIT), "OVDJ_UPDATE": str(UPDATE), "OVDJ_UPDATE_DIR": str(self.t / "var"),
            "OVDJ_UPDATE_KEYS": str(self.t / "keys"), "OVDJ_KIT_VERSION": str(self.t / "version"), "OVDJ_UPDATE_STEP": "0.3", "PATH": f"{self.t}/bin:{os.environ['PATH']}"}
        for key in ("right", "wrong"):
            (self.t / key).write_text(key)
        (self.t / "keys/release.pem").write_text("right")
        (self.t / "oci/index.json").write_text("{}")
        (self.t / "oci/blobs/a").write_bytes(os.urandom(6_000_000))
        self._run(UPDATE, "state")
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.bind(str(self.t / "sock"))
        self.sock.listen(8)
        threading.Thread(target=self._answer, daemon=True).start()
        self._github()

    def _answer(self):
        """As systemd does it: one script for each question."""
        while True:
            try:
                q, _ = self.sock.accept()
            except OSError:
                return
            lib = BuiltIn().get_library_instance("OvdjDesktop")
            subprocess.Popen([str(KIT / "ovdj-kit"), "answer"], stdin=q, stdout=q, stderr=open(self.t / "answer.log", "a"), env=self.env | {"OVDJ_KIT_PORT": str(lib.ovcp_port)})
            q.close()

    def _github(self):
        kit = self

        class Page(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                f = kit.t / "release" / self.path.rsplit("/", 1)[1]
                if not f.is_file():
                    return self.send_error(404)
                data = f.read_bytes()
                self.send_response(200)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                # an update takes its time
                for i in range(0, len(data), 500_000):
                    self.wfile.write(data[i : i + 500_000])
                    if len(data) > 1_000_000:
                        time.sleep(0.2)

        (self.t / "release").mkdir()
        self.web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
        threading.Thread(target=self.web.serve_forever, daemon=True).start()
        os.environ["OVDJ_RELEASES"] = f"http://127.0.0.1:{self.web.server_port}/latest"

    @keyword
    def publish_a_release(self, version, key="right"):
        name = f"ovdj-kit-{version}-{ARCH}.ovdj-update"
        out = self.t / "release" / name
        self._run(sys.executable, KIT / "image/make-update.py", "--channel", "release", "--key", self.t / key, "--version", version, "--arch", ARCH, self.t / "oci", out)
        at = f"http://127.0.0.1:{self.web.server_port}"
        asset = {"name": name, "size": out.stat().st_size, "browser_download_url": f"{at}/{name}"}
        (self.t / "release/latest").write_text(json.dumps({"tag_name": f"v{version}", "html_url": f"{at}/v{version}", "assets": [asset]}))

    @keyword
    def the_kit_should_have(self, which, name, password, country, within=10):
        """`which` is own or venue: what NetworkManager and the Wi-Fi card are given."""
        def now():
            f = self.t / f"root/etc/NetworkManager/system-connections/ovdj-{which}.nmconnection"
            has = dict(l.split("=", 1) for l in f.read_text().split("\n") if "=" in l) if f.exists() else {}
            return has.get("ssid"), has.get("psk"), (self.t / "root/etc/modprobe.d/ovdj-kit.conf").read_text().strip()[-2:], (self.t / "root/etc/ovdj-kit/as-it-came").exists()

        end = time.time() + float(within)
        while (got := now()) != (name, password, country, False):
            if time.time() > end:
                raise AssertionError(f"The kit has {got}")
            time.sleep(0.2)

    @keyword
    def the_kit_is_set_up(self):
        (self.t / "root/etc/ovdj-kit/as-it-came").unlink(missing_ok=True)
        (self.t / "root/run/ovdj-network").write_text("set up\n")

    @keyword
    def the_kit_has_no_country(self):
        (self.t / "root/etc/modprobe.d/ovdj-kit.conf").write_text("")
        (self.t / "root/run/ovdj-network").write_text("no country\n")

    @keyword
    def the_kit_is_new_again(self):
        (self.t / "root/etc/ovdj-kit/as-it-came").touch()
        (self.t / "root/run/ovdj-network").write_text("new\n")

    @keyword
    def the_sound_card_should_have_been_told(self, level, times=1):
        """`times`: how many changes there have been in all."""
        volume = self._run(KIT / "level.py", "volume", level).stdout.strip()
        told = [l.split()[-1] for l in (self.t / "sound.log").read_text().splitlines() if "level.py set" in l] if (self.t / "sound.log").exists() else []
        if len(told) != int(times) or told[-1] != volume:
            raise AssertionError(f"The card was told {told}, not {times} times and last {volume}")

    @keyword
    def the_sound_card_takes_nothing(self):
        (self.t / "no-sound").touch()

    @keyword
    def the_venues_network_is_gone(self):
        """As `ovdj-kit watch` does it after two minutes."""
        (self.t / "active").write_text("OV DJ kit:activated\n")
        (self.t / "root/run/ovdj-network").write_text("gone\n")

    @keyword
    def kit_should_have_restarted(self, times=1, within=20):
        end = time.time() + float(within)
        while time.time() < end:
            if self._log().count("reboot") == int(times):
                return
            time.sleep(0.2)
        raise AssertionError(f"Not {times} restarts: {self._log()}")

    @keyword
    def kit_should_not_have_restarted(self, times=0):
        if self._log().count("reboot") != int(times):
            raise AssertionError(f"More than {times} restarts: {self._log()}")

    def _log(self):
        return (self.t / "log").read_text().split("\n") if (self.t / "log").exists() else []

    @keyword
    def kit_starts_again_with(self, version):
        """The server is stopped before this, and started after it."""
        (self.t / "version").write_text(version + "\n")
        state = self.t / "var/state.json"
        state.write_text(json.dumps(json.loads(state.read_text()) | {"boot": "before"}))
        self._run(UPDATE, "start")

    @keyword
    def remove_the_kit(self):
        if self.sock:
            self.sock.close()
        if self.web:
            self.web.shutdown()
        if self.t and (self.t / "pid").exists():
            subprocess.run([str(self.t / "bin/systemctl"), "stop"], env=self.env)
        for k in ("OVDJ_KIT_SOCKET", "OVDJ_LEVEL_STATE", "OVDJ_NETWORK_STATE", "OVDJ_UPDATE_STATE", "XDG_DATA_HOME", "OVDJ_RELEASES"):
            os.environ.pop(k, None)
