#!/usr/bin/env python3
"""Tests of check.py: a small repository that is in order, and one thing wrong at a time."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).parent))
import check

GOOD = """[DOCUMENT]
TITLE: SEC: security

[[SECTION]]
TITLE: Doors

[REQUIREMENT]
UID: SEC-1
STATUS: Implemented
PRIORITY: M
VERIFICATION: T
CLAUSE: EN 18031-1 6.1; CRA Article 14
ISSUES: #1, #22
DECISION: 0014
TITLE: Shut
STATEMENT: The door is shut.
CARRIED_OUT_BY: RP-1, RP-2
VERIFIED_BY: tests/door.py (is_shut, is_still_shut); G2 step 3; G2 step 3a

[REQUIREMENT]
UID: SEC-2
STATUS: Draft
PRIORITY: S
VERIFICATION: T
CLAUSE: EN 18031-2 6.7
ISSUES: #1
TITLE: Locked
STATEMENT: The door is locked.

[[/SECTION]]
"""


class Check(unittest.TestCase):
    def wrong(self, old="", new="", extra=None):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name, text in {
                "requirements/08-sec.sdoc": GOOD.replace(old, new) if old else GOOD,
                "requirements/06-rp.md": "| ID |\n|---|\n| RP-1 | One |\n| RP-2 | Two |\n",
                "docs/decisions/0014-x.md": "",
                "docs/acceptance-test.md": "### G1. A\n\n4. Four\n\n### G2. B\n\n3. Three\n- 3a. More\n\n### G3. C\n\n5. Five\n",
                "tests/door.py": "def is_shut(): pass\ndef is_still_shut(): pass  # SEC-1\n",
                **(extra or {}),
            }.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text)
            if old:
                self.assertIn(old, GOOD)
            return check.check(root, [str(f.relative_to(root)) for f in root.rglob("*") if f.is_file()])

    def test_in_order(self):
        self.assertEqual(self.wrong(), [])

    def test_a_test_that_names_no_row(self):
        self.assertEqual(self.wrong(extra={"tests/a.robot": "Tags  SEC-2\nTags  SEC-3  KT-9\n"}), ["tests/a.robot:2: SEC-3 is no requirement", "tests/a.robot:2: KT-9 is no requirement"])

    def test_an_id_given_to_two_rows(self):
        self.assertEqual(self.wrong(extra={"requirements/05-rw.md": "| RW-1 | One |\n| RW-1 | Another |\n"}), ["RW-1 is the ID of 2 rows"])

    def test_what_only_looks_like_an_id(self):
        self.assertEqual(self.wrong(extra={"a.txt": "RUSTSEC-2027-0001 SEC-x X-KT-7 SEC-12b"}), [])

    def test_a_row_taken_away_or_an_id_used_twice(self):
        for other in ("SEC-1", "SEC-3", "KT-2"):
            self.assertIn("08-sec.sdoc: the IDs are not 1 to 2, once each, of one area", self.wrong("UID: SEC-2", f"UID: {other}"))

    def test_what_a_row_points_at_is_there(self):
        for old, new, said in (
            ("RP-2", "RP-3", "CARRIED_OUT_BY: RP-3 is no row of the Markdown areas"),
            ("DECISION: 0014", "DECISION: 0015", "DECISION: there is no 0015"),
            ("tests/door.py", "tests/gate.py", "VERIFIED_BY: tests/gate.py is no file"),
            ("is_still_shut", "is_open", "VERIFIED_BY: tests/door.py has no is_open"),
            ("G2 step 3;", "G2 step 5;", "VERIFIED_BY: G2 step 5 is not in docs/acceptance-test.md"),
            ("G2 step 3a", "G9 step 1", "VERIFIED_BY: G9 step 1 is not in docs/acceptance-test.md"),
            ("CLAUSE: EN 18031-1 6.1; CRA Article 14\n", "", "no CLAUSE"),
            ("6.1;", "five;", "CLAUSE is not understood: EN 18031-1 five"),
            ("#1, #22", "1", "ISSUES is not a list such as #532, #604"),
            ("VERIFIED_BY: tests/door.py (is_shut, is_still_shut); G2 step 3; G2 step 3a\n", "", "built, and nothing in VERIFIED_BY"),
        ):
            with self.subTest(said):
                self.assertEqual(self.wrong(old, new), ["08-sec.sdoc: SEC-1: " + said])


if __name__ == "__main__":
    unittest.main()
