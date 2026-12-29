"""The kit's own script (`packaging/kit/ovdj-kit`) at a NetworkManager made up for a test (#662): the power goes at any step of a change of network, and the kit starts again.
Run as a program, this is its `nmcli`. Nothing here touches this computer's network: the script has another root folder, and stand-ins for every command that changes a system."""
import os, pathlib, re, shutil, signal, subprocess, sys, time

FILES = {"OV DJ kit": "ovdj-own", "OV DJ venue": "ovdj-venue"}
KIT = pathlib.Path(__file__).resolve().parents[2] / "packaging/kit/ovdj-kit"


class Air:
    """What NetworkManager knows: the files, which connection is up (`active`), and the networks that are there with their passwords (`air`)."""

    def __init__(self, w):
        self.w, self.files = w, w / "root/etc/NetworkManager/system-connections"

    def file(self, name):
        return self.files / f"{FILES[name]}.nmconnection"

    def has(self, name, key):
        m = re.search(rf"^{key}=(.*)$", self.file(name).read_text(), re.M)
        return m and m[1]

    @property
    def active(self):
        return (self.w / "active").read_text()

    @active.setter
    def active(self, name):
        (self.w / "active").write_text(name)

    def there(self, name):
        return self.file(name).exists() and (name == "OV DJ kit" or f"{self.has(name, 'ssid')} {self.has(name, 'psk')}" in (self.w / "air").read_text().splitlines())

    def by_itself(self):
        """What NetworkManager starts when nothing is up."""
        may = [n for n in FILES if self.there(n) and self.has(n, "autoconnect") != "false"]
        self.active = max(may, key=lambda n: int(self.has(n, "autoconnect-priority") or 0), default="")

    def nmcli(self, said):
        name = next((n for n in FILES if n in said), None)
        if "TYPE device" in said:
            print("wifi")
        elif "--active" in said:
            print(f"{self.active}{':activated' if 'STATE' in said else ''}" if self.active else "", end="\n" if self.active else "")
        elif "IP4.ADDRESS" in said and self.active == name:
            print("192.168.7.31/24")
        elif "connection load" in said and not self.active:
            self.by_itself()
        elif "connection up" in said:
            if not self.there(name):
                self.by_itself()
                return 4
            self.active = name
        elif "connection delete" in said:
            if not self.file(name).exists():
                return 10
            self.file(name).unlink()
            if self.active == name:
                self.by_itself()
        return 0


# counts the steps of the script, and stops it before or after the one named in `dies`
STEP = """#!/bin/bash
n=$(($(cat {w}/n) + 1)); echo $n >{w}/n
dies() {{ [ "$1" != "$(cat {w}/dies)" ] || {{ echo "$2" >{w}/died; kill -9 "$(cat {w}/pid)"; exit 1; }}; }}
dies "$n before" "before {x} $*"; {real} "$@"; r=$?; dies "$n after" "after {x} $*"
exit $r
"""


# `watcher` says on, off, or stuck: off, and it cannot be turned on
SYSTEMCTL = """#!/bin/bash
case "$*" in
*is-enabled*ovdj-kit-network*) grep -qx on {w}/watcher ;;
*enable*ovdj-kit-network*) ! grep -qx stuck {w}/watcher && echo on >{w}/watcher ;;
esac
"""


class Kit:
    def __init__(self, folder):
        self.w, self.air = pathlib.Path(folder), Air(pathlib.Path(folder))

    def new(self):
        """A kit that is set up, on its own network."""
        shutil.rmtree(self.w, ignore_errors=True)
        for d in ("bin", "root/run", "root/etc/NetworkManager/system-connections"):
            (self.w / d).mkdir(parents=True)
        for x, text in {"n": "0", "dies": "", "active": "", "air": "Arena hejhej123\nOther hejhej123\n"}.items():
            (self.w / x).write_text(text)
        for x, real in ("nmcli", f"{sys.executable} {pathlib.Path(__file__).resolve()} {self.w}"), ("mv", shutil.which("mv")), ("rm", shutil.which("rm")):
            (self.w / "bin" / x).write_text(STEP.format(w=self.w, x=x, real=real))
        for x in "firewall-cmd", "usermod", "loginctl", "runuser", "chown":
            (self.w / "bin" / x).write_text("#!/bin/sh\n")
        # the second in which a screen hears that it is on its way
        (self.w / "bin/sleep").write_text(f'#!/bin/sh\n[ "$1" = 1 ] || exec {shutil.which("sleep")} "$@"\n')
        # of the services only the one that watches the network matters: on in a kit that is set up
        (self.w / "bin/systemctl").write_text(SYSTEMCTL.format(w=self.w))
        self.watcher("on")
        (self.w / "bin/id").write_text("#!/bin/sh\nexit 1\n")
        for x in (self.w / "bin").iterdir():
            x.chmod(0o755)
        self.air.file("OV DJ kit").write_text("[connection]\nid=OV DJ kit\ntype=wifi\nzone=ovdj\nautoconnect-priority=0\n\n[wifi]\nssid=OV DJ\nmode=ap\n\n[wifi-security]\nkey-mgmt=wpa-psk\npsk=abcd2345ef\n")
        self.air.by_itself()

    def watcher(self, is_):
        (self.w / "watcher").write_text(f"{is_}\n")

    def keep(self, name):
        shutil.rmtree(self.w.with_name(f"{self.w.name}-{name}"), ignore_errors=True)
        shutil.copytree(self.w, self.w.with_name(f"{self.w.name}-{name}"))

    def again(self, name):
        """As it was when it was kept."""
        shutil.rmtree(self.w)
        shutil.copytree(self.w.with_name(f"{self.w.name}-{name}"), self.w)

    def script(self, word, **more):
        env = os.environ | {"OVDJ_KIT_ROOT": str(self.w / "root"), "PATH": f"{self.w}/bin:{os.environ['PATH']}", "OVDJ_KIT_FIRST": "1", "OVDJ_KIT_GONE": "1", "OVDJ_KIT_LOOK": "0.1"}
        return subprocess.Popen(["bash", "-c", f'echo $$ >{self.w}/pid; exec bash {KIT} {word}'], env=env, stderr=subprocess.DEVNULL, start_new_session=True, **more)

    def ask(self, *lines, dies=""):
        """What a screen asks for. Where the power went, if it did: then nothing of the script is left."""
        (self.w / "n").write_text("0"), (self.w / "dies").write_text(dies)
        p = self.script("answer", stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True)
        p.communicate("".join(f"{l}\n" for l in lines), timeout=60)
        (self.w / "dies").write_text("")
        died = self.w / "died"
        return died.read_text().strip().replace(str(self.w / "root"), "") if died.exists() else None

    def boot(self, most=4):
        """The network it has after a start: from NetworkManager, and from the service that watches it if that is on."""
        self.air.by_itself()
        self.script("start", stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL).wait(30)
        if (self.w / "watcher").read_text() == "on\n":
            p, end = self.script("watch", stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL), time.monotonic() + most
            while not self.air.active and time.monotonic() < end:
                time.sleep(.05)
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
        return self.air.active


if __name__ == "__main__":
    sys.exit(Air(pathlib.Path(sys.argv[1])).nmcli(" ".join(sys.argv[2:])))
