"""Robot Framework keywords for a USB stick in a portable kit's socket (#616). The stick is a disk image with FAT32 on it, and what is
done with it is the kit's own program (packaging/kit/image/files/usr/libexec/ovdj/ovdj-usb), which reads the image as it reads a stick.
Only root can mount: here the image's files are copied out in place of that, and taken away when it is unmounted."""

import array
import math
import os
import subprocess
import tempfile
import wave
from pathlib import Path

from robot.api.deco import keyword, library

USB = Path(__file__).resolve().parents[4] / "packaging/kit/image/files/usr/libexec/ovdj/ovdj-usb"
# mount -c -t TYPE -o OPTIONS DEVICE . in the folder, umount -A -l DEVICE, and runuser -u USER -- COMMAND; no disk of this computer is asked about
FAKES = {
    "mount": '#!/bin/sh\necho "$*" >>"$STICK_AT/log"\nmcopy -s -n -Q -m -i "$6" ::"*" "$7"\n',
    "umount": '#!/bin/sh\nfind "$(cat "$OVDJ_USB_RUN/${3##*/}")" -mindepth 1 -delete\n',
    "runuser": '#!/bin/sh\nshift 3; exec "$@"\n',
    "lsblk": "#!/bin/sh\n",
}


@library(scope="SUITE", auto_keywords=False)
class UsbStick:
    def __init__(self):
        self.t = None

    @keyword
    def make_a_usb_stick(self, name, *songs):
        """A stick called `name`, with songs of 20 s; one that ends with .ovdj-update is only a file with that name."""
        self.t = self.t or Path(tempfile.mkdtemp(prefix="ovdj-stick-robot-"))
        for d in ("bin", "dev"):
            (self.t / d).mkdir(exist_ok=True)
        for f, text in FAKES.items():
            (self.t / "bin" / f).write_text(text)
            (self.t / "bin" / f).chmod(0o755)
        image, files = self.t / f"{name}.img", self.t / f"{name}-files"
        for n, song in enumerate(songs):
            at = files / song
            at.parent.mkdir(parents=True, exist_ok=True)
            if not song.endswith(".wav"):
                at.write_text("not looked at here")
                continue
            with wave.open(str(at), "wb") as w:
                w.setnchannels(1)
                w.setsampwidth(2)
                w.setframerate(8000)
                w.writeframes(array.array("h", (int(9000 * math.sin(i / (5 + n))) for i in range(20 * 8000))).tobytes())
        env = os.environ | {"LC_ALL": "C.UTF-8"}
        with open(image, "wb") as f:
            f.truncate(40 << 20)
        subprocess.run(["mkfs.vfat", "-F", "32", "-n", name, image], check=True, capture_output=True, env=env)
        subprocess.run(["mcopy", "-s", "-Q", "-i", image, *files.iterdir(), "::"], check=True, capture_output=True, env=env)

    def _kit(self, what, music, part):
        env = os.environ | {"PATH": f"{self.t}/bin:{os.environ['PATH']}:/usr/sbin", "STICK_AT": str(self.t), "OVDJ_MUSIC": str(music), "OVDJ_USB_RUN": str(self.t / "run"), "OVDJ_DEV": str(self.t / "dev")}
        r = subprocess.run([USB, what, part], env=env, capture_output=True, text=True)
        if r.returncode:
            raise AssertionError(f"ovdj-usb {what}: {r.stdout}{r.stderr}")
        return r.stdout

    @keyword
    def put_the_stick_in(self, name, music, part="sda1"):
        """As systemd does it when the kit sees the stick."""
        at = self.t / "dev" / part
        at.unlink(missing_ok=True)
        at.symlink_to(self.t / f"{name}.img")
        return self._kit("add", music, part)

    @keyword
    def pull_the_stick_out(self, music, part="sda1"):
        (self.t / "dev" / part).unlink()
        return self._kit("remove", music, part)

    @keyword
    def the_stick_is_only_read(self):
        """How it was mounted."""
        said = (self.t / "log").read_text()
        if not all("-o ro,nosuid,nodev,noexec,utf8" in line for line in said.splitlines()):
            raise AssertionError(said)
