#!/usr/bin/python3
"""Tests what a USB stick is called in the music folder (#616, #635), with disk images of each kind and the real blkid; mount, umount and lsblk are stand-ins.
Needs mkfs.vfat, mkfs.exfat and mkntfs. Requirements: RP-220."""

import os, pathlib, subprocess, tempfile, unittest

USB = pathlib.Path(__file__).resolve().parent / "image/files/usr/libexec/ovdj/ovdj-usb"


class Sticks(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.t = pathlib.Path(t.name)
        for d in "bin", "dev", "Music", "run":
            (self.t / d).mkdir()
        # what is mounted has something in it, or its folder is one that a power cut left
        for name, does in {"mount": 'for at; do :; done; touch "$at/song.mp3"', "umount": 'rm "$(cat "$OVDJ_USB_RUN/${3##*/}")/song.mp3"', "lsblk": ":", "runuser": 'shift 3; exec "$@"'}.items():
            (self.t / "bin" / name).write_text(f"#!/bin/sh\n{does}\n")
            (self.t / "bin" / name).chmod(0o755)
        self.env = os.environ | {"PATH": f"{self.t}/bin:{os.environ['PATH']}:/usr/sbin", "OVDJ_MUSIC": str(self.t / "Music"), "OVDJ_USB_RUN": str(self.t / "run"), "OVDJ_DEV": str(self.t / "dev")}

    def usb(self, what, part):
        r = subprocess.run([USB, what, part], env=self.env, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)

    def folders(self):
        return sorted(os.listdir(os.fsencode(self.t / "Music/USB"))) if (self.t / "Music/USB").exists() else []

    def stick(self, kind, name, part="sda1"):
        """A stick of that kind with that name (bytes: as it is on a FAT32 one)."""
        at = self.t / "dev" / part
        with open(at, "wb") as f:
            f.truncate(40 << 20)
        raw = isinstance(name, bytes)
        make = {"vfat": ["mkfs.vfat", "-F", "32", "-s", "1", "-n", "x" * len(name) if raw else name], "exfat": ["mkfs.exfat", "-L", name], "ntfs": ["mkntfs", "-F", "-Q", "-L", name]}[kind]
        subprocess.run([*make, at], env=self.env | {"LC_ALL": "C.UTF-8"}, check=True, capture_output=True)
        if raw:  # in the boot sector and in the root folder
            b = at.read_bytes()
            old = b"x" * len(name) + b" " * (11 - len(name))
            self.assertEqual(b.count(old), 3)  # and in the boot sector's copy
            at.write_bytes(b.replace(old, name.ljust(11)))

    def named(self, kind, name):
        self.stick(kind, name)
        self.usb("add", "sda1")
        found = self.folders()
        self.usb("remove", "sda1")
        self.assertEqual(self.folders(), [])
        self.assertEqual(len(found), 1, found)
        return found[0].decode()  # Engine leaves out what is not UTF-8

    def test_it_has_its_own_name(self):
        self.assertEqual(self.named("vfat", "RINK"), "RINK")
        self.assertEqual(self.named("exfat", "Måns låtar"), "Måns låtar")
        self.assertEqual(self.named("ntfs", "Måns / musik"), "Måns - musik")
        self.assertEqual(self.named("ntfs", "a\\b M-CM-% $HOME `id`"), "a-b M-CM-% $HOME `id`")
        self.assertEqual(self.named("exfat", "..hem "), "hem")

    def test_a_fat32_one_named_by_windows(self):
        self.assertEqual(self.named("vfat", "MÅNS ÖST".encode("cp850")), "MÅNS ÖST")
        self.assertEqual(self.named("vfat", "LÅTAR".encode()), "LÅTAR", "or by a program that writes UTF-8")

    def test_a_long_name_is_cut_and_no_letter_is(self):
        self.assertEqual(self.named("ntfs", "å" * 32), "å" * 32, "the longest that Windows takes")
        # blkid itself gets a letter wrong where a sector ends, about 64 letters in
        self.assertTrue(self.named("ntfs", "å" * 120).startswith("å" * 60))
        long = self.named("ntfs", "a" + "音" * 120)
        self.assertTrue(long.startswith("a" + "音" * 60) and 230 < len(long.encode()) <= 240, long)

    def test_it_is_not_laid_where_a_link_leads(self):
        """This is root, and the music folder is of a user that somebody may have got in as (#891)."""
        elsewhere = self.t / "etc"
        elsewhere.mkdir()
        self.stick("exfat", "system")
        add = lambda: subprocess.run([USB, "add", "sda1"], env=self.env, capture_output=True, text=True)
        (self.t / "Music/USB").symlink_to(elsewhere)
        self.assertNotEqual(add().returncode, 0)
        (self.t / "Music/USB").unlink()
        (self.t / "Music").rename(self.t / "was")
        (self.t / "Music").symlink_to(elsewhere)
        self.assertNotEqual(add().returncode, 0)
        self.assertEqual(list(elsewhere.rglob("system*")), [])
        # the way to the user's own folder may have one: on the kit's system /home is a link
        (self.t / "Music").unlink()
        (self.t / "was").rename(self.t / "Music")
        (self.t / "home").symlink_to(self.t)
        self.env["OVDJ_MUSIC"] = str(self.t / "home/Music")
        self.usb("add", "sda1")
        self.assertEqual(self.folders(), [b"system"])
        self.usb("remove", "sda1")
        self.assertEqual(self.folders(), [])

    def test_a_link_that_comes_while_it_is_laid(self):
        """Somebody changes the folder for a link when it has been looked at, and before the mount (#891)."""
        elsewhere = self.t / "etc"
        elsewhere.mkdir()
        self.stick("exfat", "system")
        at = self.t / "Music/USB/system"
        mount = self.t / "bin/mount"
        mount.write_text(f'#!/bin/sh\nmv "{at}" "{at}.was"; ln -s "{elsewhere}" "{at}"\n' + mount.read_text())
        self.usb("add", "sda1")
        self.assertEqual(os.listdir(elsewhere), [])
        self.assertEqual(os.listdir(f"{at}.was"), ["song.mp3"], "it is laid in the folder that was looked at")

    def test_one_without_a_name_and_two_with_the_same(self):
        self.assertRegex(self.named("exfat", ""), r"^[0-9A-F]{4}-[0-9A-F]{4}$")
        for part in "sda1", "sdb1":
            self.stick("exfat", "Låtar", part)
            self.usb("add", part)
        self.assertEqual([f.decode() for f in self.folders()], ["Låtar", "Låtar 2"])
        self.usb("remove", "sda1")
        self.assertEqual([f.decode() for f in self.folders()], ["Låtar 2"])


if __name__ == "__main__":
    unittest.main()
