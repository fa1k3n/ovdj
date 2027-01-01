#!/usr/bin/python3
"""The list of the image's packages, and the check of it (#665), with made-up packages and advisories. Needs no rpm and no network."""

import datetime, pathlib, sys, unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).parent))
import parts

DAY = datetime.date(2027, 1, 15)
RPMS = [["skate", "0", "1.2", "3.fc45", "aarch64", "MIT", "skate-1.2-3.fc45.src.rpm"], ["puck-libs", "4", "5.0^git1", "1.fc45", "noarch", "GPL-3.0-only", "puck-5.0-1.src.rpm"],
        ["kernel", "0", "7.1", "1.fc45", "aarch64", "GPL-2.0-only", "k.src.rpm"], ["kernel", "0", "7.3", "1.fc45", "aarch64", "GPL-2.0-only", "k.src.rpm"],
        ["gpg-pubkey", "0", "abc", "1", "(none)", "pubkey", "(none)"]]


def older(a, b):  # good enough for the versions here; rpm's own is used for real
    return (int(a[0]), a[1], a[2]) < (int(b[0]), b[1], b[2])


def advisory(name, *packages, kind="security"):
    return {"Name": name, "Type": kind, "Severity": "Important", "references": [], "collections": {"packages": list(packages)}}


class Parts(unittest.TestCase):
    def setUp(self):
        self.bom = parts.listed(RPMS, "45", "1.0", datetime.datetime(2027, 1, 15, 12))
        self.has, self.fedora = parts.packages(self.bom)

    def found(self, *advisories):
        return [(a["Name"], names) for a, names in parts.holes(self.has, advisories, older)]

    def test_the_list(self):
        self.assertEqual((self.bom["bomFormat"], self.bom["metadata"]["component"]["version"], self.fedora), ("CycloneDX", "1.0", "45"))
        self.assertEqual([c["name"] for c in self.bom["components"]], ["kernel", "kernel", "puck-libs", "skate"], "a key is no package")
        self.assertEqual(self.bom["components"][2]["purl"], "pkg:rpm/fedora/puck-libs@5.0%5Egit1-1.fc45?arch=noarch&distro=fedora-45&epoch=4")
        self.assertEqual(self.has["puck-libs", "noarch"], [("4", "5.0^git1", "1.fc45")])
        self.assertEqual(len({c["bom-ref"] for c in self.bom["components"]}), 4)

    def test_where_the_source_is(self):
        rpms = [*RPMS[:2], RPMS[0], ["ovdj-kit", "0", "1.0", "1", "noarch", "GPL-3.0-only", "ovdj-1.0-1.src.rpm"], ["gtk+", "0", "1", "1", "noarch", "LGPL", "gtk+-two-1^a-1.fc45.src.rpm"], RPMS[4]]
        at = "https://kojipkgs.fedoraproject.org/packages/"
        self.assertEqual(parts.sources(parts.listed(rpms, "45", "1.0", datetime.datetime(2027, 1, 15))),
                         [at + "gtk+-two/1^a/1.fc45/src/gtk%2B-two-1%5Ea-1.fc45.src.rpm", at + "puck/5.0/1/src/puck-5.0-1.src.rpm", at + "skate/1.2/3.fc45/src/skate-1.2-3.fc45.src.rpm"])
        starts = "What starts the computer, from Fedora: the package, its licence and its source (#991)\r\nuboot-images-armv8 2027.01-1.fc45: GPL-2.0-only: uboot-tools-2027.01-1.fc45.src.rpm\r\n"
        self.assertEqual(parts.sources(parts.listed(rpms, "45", "1.0", datetime.datetime(2027, 1, 15)), starts)[-1], at + "uboot-tools/2027.01/1.fc45/src/uboot-tools-2027.01-1.fc45.src.rpm")

    def test_a_missing_update_is_found(self):
        self.assertEqual(self.found(advisory("F-1", "skate-1.2-4.fc45.src", "skate-1.2-4.fc45.x86_64", "skate-1.2-4.fc45.aarch64")), [("F-1", ["skate"])])
        self.assertEqual(self.found(advisory("F-2", "puck-libs-5:1.0-1.fc45.noarch")), [("F-2", ["puck-libs"])], "the epoch goes first")

    def test_what_is_no_hole_here(self):
        self.assertEqual(self.found(advisory("same", "skate-1.2-3.fc45.aarch64"), advisory("before", "skate-1.1-9.fc45.aarch64"), advisory("another arch", "skate-1.3-1.fc45.x86_64"),
                                    advisory("not here", "goal-2-1.fc45.aarch64"), advisory("the older kernel", "kernel-7.2-1.fc45.aarch64"),
                                    advisory("no security", "skate-2.0-1.fc45.aarch64", kind="bugfix")), [])

    def test_a_reason_holds_until_its_day(self):
        found = parts.holes(self.has, [advisory("F-1", "skate-1.3-1.fc45.aarch64")], older)
        why = {"id": "F-1", "reason": "nobody skates here", "until": DAY}
        self.assertEqual(parts.judged(found, [why], DAY), ([], [(found[0], "nobody skates here")]))
        self.assertEqual(parts.judged(found, [why], DAY + datetime.timedelta(1)), (found, []))
        self.assertEqual(parts.judged(found, [why | {"id": "F-2"}], DAY), (found, []))
        for bad in (why | {"reason": " "}, why | {"until": "soon"}, {"id": "F-1"}):
            with self.assertRaises(SystemExit):
                parts.judged(found, [bad], DAY)


if __name__ == "__main__":
    unittest.main()
