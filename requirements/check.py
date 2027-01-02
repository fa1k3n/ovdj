#!/usr/bin/env python3
"""Checks the requirements that are written in StrictDoc (#791) against the rest of the repository. StrictDoc itself checks their form.

    requirements/check.py            check
    requirements/check.py --drafts   list the rows that wait for the owner, as Markdown
"""
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AREAS = ("KT", "SEC")
CLAUSE = re.compile(r"EN 18031-[12] 6\.\d+(\.\d+)?|CRA (Annex|Article) .+")


def rows(text):
    """The rows of an .sdoc file: a dict each, with the section's title as SECTION."""
    section, found = "", []
    for block in re.split(r"\n(?=\[)", text):
        if block.startswith("[[SECTION]]"):
            section = re.search(r"^TITLE: (.*)", block, re.M)[1]
        if block.startswith("[REQUIREMENT]"):
            row = dict(re.findall(r"^([A-Z_]+): (.*)$", block, re.M))
            row["SECTION"] = section
            found.append(row)
    return found


def split(row, field):
    """`a; b (x; y)` has two parts: a semicolon in brackets does not count."""
    return [part.strip() for part in re.split(r";(?![^(]*\))", row.get(field, "")) if part.strip()]


def verified_by(root, part, acceptance):
    """What is wrong with one part of VERIFIED_BY: a step such as `G14 step 7`, or a file with the names of its tests in brackets."""
    step = re.fullmatch(r"([A-H]\d+) step (\d+[a-z]?)", part)
    if step:
        chapter = re.search(rf"^### {step[1]}\. .*?(?=^##|\Z)", acceptance, re.M | re.S)
        if not chapter or not re.search(rf"^(- )?{step[2]}\. ", chapter[0], re.M):
            return f"{part} is not in docs/acceptance-test.md"
        return None
    file, _, names = part.rstrip(")").partition(" (")
    if not (root / file).is_file():
        return f"{file} is no file"
    text = (root / file).read_text()
    missing = [name for name in names.split(", ") if name and not re.search(rf"\b{re.escape(name)}\b", text)]
    return f"{file} has no {', '.join(missing)}" if missing else None


def check(root, files):
    """Everything that is wrong, one line each. `files` are the repository's files, relative to `root`."""
    wrong, known = [], set()
    each = [m for f in sorted((root / "requirements").glob("0*.md")) for m in re.findall(r"^\| ([A-Z]{2}-\d+) \|", f.read_text(), re.M)]
    old = set(each)
    # two pull requests that each took the next free one
    wrong += [f"{one} is the ID of {each.count(one)} rows" for one in sorted(old) if each.count(one) > 1]
    decisions = {f.name[:4] for f in (root / "docs/decisions").glob("[0-9]*.md")}
    acceptance = (root / "docs/acceptance-test.md").read_text()
    for path in sorted((root / "requirements").glob("*.sdoc")):
        found = rows(path.read_text())
        area = found[0]["UID"].split("-")[0] if found else "?"
        # an ID is never used again and a row never taken away, so there are no holes
        numbers = [int(row["UID"].split("-")[1]) for row in found if row["UID"].startswith(area + "-")]
        if area not in AREAS or len(numbers) != len(found) or sorted(numbers) != list(range(1, len(found) + 1)):
            wrong.append(f"{path.name}: the IDs are not 1 to {len(found)}, once each, of one area")
        known |= {row["UID"] for row in found}
        for row in found:
            say = lambda what: wrong.append(f"{path.name}: {row['UID']}: {what}")
            if area == "SEC" and not row.get("CLAUSE"):
                say("no CLAUSE")
            for part in split(row, "CLAUSE"):
                if not CLAUSE.fullmatch(part):
                    say(f"CLAUSE is not understood: {part}")
            if not re.fullmatch(r"#\d+(, #\d+)*", row.get("ISSUES", "")):
                say("ISSUES is not a list such as #532, #604")
            for one in filter(None, re.split(r",\s*", row.get("CARRIED_OUT_BY", ""))):
                if one not in old:
                    say(f"CARRIED_OUT_BY: {one} is no row of the Markdown areas")
            for one in filter(None, re.split(r",\s*", row.get("DECISION", ""))):
                if one not in decisions:
                    say(f"DECISION: there is no {one}")
            for part in split(row, "VERIFIED_BY"):
                bad = verified_by(root, part, acceptance)
                if bad:
                    say("VERIFIED_BY: " + bad)
            if row.get("STATUS") in ("Implemented", "Verified") and not row.get("VERIFIED_BY"):
                say("built, and nothing in VERIFIED_BY")
    for file in files:
        try:
            text = (root / file).read_text()
        except (UnicodeDecodeError, OSError):
            continue
        for number, line in enumerate(text.splitlines(), 1):
            for one in re.findall(rf"(?<![\w-])(?:{'|'.join(AREAS)})-\d+\b", line):
                if one not in known:
                    wrong.append(f"{file}:{number}: {one} is no requirement")
    return wrong


def drafts(root):
    for path in sorted((root / "requirements").glob("*.sdoc")):
        section = None
        for row in rows(path.read_text()):
            if row["STATUS"] == "Draft":
                if section != row["SECTION"]:
                    section = row["SECTION"]
                    print(f"\n**{row['UID'].split('-')[0]}: {section}**\n")
                print(f"- [ ] **{row['UID']}** {row['TITLE']} ({row['ISSUES']}): {row['STATEMENT']}")


if __name__ == "__main__":
    if sys.argv[1:] == ["--drafts"]:
        drafts(ROOT)
        sys.exit()
    tracked = subprocess.run(["git", "-c", f"safe.directory={ROOT}", "ls-files"], cwd=ROOT, check=True, capture_output=True, text=True).stdout.splitlines()
    # the test of this script has IDs that are not there, on purpose
    bad = check(ROOT, [f for f in tracked if f != "requirements/test_check.py"])
    print("\n".join(bad) or "the requirements in StrictDoc are in order")
    sys.exit(bool(bad))
