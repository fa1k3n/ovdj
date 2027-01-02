#!/usr/bin/python3
"""The licences of the crates that are built into a program, with their texts (#991): most of them ask that the text goes with the program.

    packaging/licences.py CRATE [FEATURES] >LICENSES-crates.txt

CRATE is one of this repository's: ovdj-engine, ovdj-desktop-sound (what OV DJ Desktop has built in) or ovdj-tray, with its FEATURES as cargo takes them. A crate that has no text in it is listed as that, with its licence's name and its authors."""

import json, pathlib, subprocess, sys

NAMES = ("licen", "copying", "copyright", "notice", "unlicense")
CODE = (".rs", ".py", ".c", ".h", ".cc", ".cpp", ".hpp", ".lua", ".toml", ".json", ".yml", ".yaml", ".sh", ".png", ".svg")


def texts(folder):
    """The files of a crate that are licences, also of what it has brought in from others, deeper down"""
    if not folder.is_dir():
        sys.exit(f"{folder} is not there: its licences cannot be read")
    found = [f for f in folder.rglob("*") if f.is_file() and f.suffix.lower() not in CODE and (f.name.lower().startswith(NAMES) or f.parent.name.lower() in ("licenses", "licences", "license", "licence"))]
    return [(f.relative_to(folder).as_posix(), t) for f in sorted(found) if (t := f.read_text(encoding="utf-8", errors="replace").strip())]


def crates(meta, name):
    """Every crate that is built into this one: not those that only the tests, or the build itself, need"""
    by = {p["id"]: p for p in meta["packages"]}
    needs = {n["id"]: [d["pkg"] for d in n["deps"] if any(k["kind"] is None for k in d["dep_kinds"])] for n in meta["resolve"]["nodes"]}
    todo, seen = [next(p["id"] for p in meta["packages"] if p["name"] == name and p["source"] is None)], set()
    while todo:
        if (i := todo.pop()) not in seen:
            seen.add(i)
            todo += needs[i]
    # our own are under the repository's licence, which goes beside this file
    return sorted((by[i] for i in seen if by[i]["source"]), key=lambda p: (p["name"], p["version"]))


def main(name, features=""):
    arch = subprocess.run(["rustc", "-vV"], check=True, capture_output=True, text=True).stdout.partition("host: ")[2].split()[0]
    meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", arch, "--features", ",".join(f"{name}/{f}" for f in features.replace(",", " ").split())],
                                     check=True, capture_output=True, encoding="utf-8", cwd=pathlib.Path(__file__).resolve().parents[1]).stdout)
    all_ = crates(meta, name)
    if not all_:
        sys.exit(f"{name} has no crates: that cannot be right")
    print(f"The crates that {name} is built with, and their licences. Their source: https://crates.io/crates/NAME/VERSION\n")
    same = {}   # a text that many have is written once
    for p in all_:
        has = texts(pathlib.Path(p["manifest_path"]).parent)
        print(f"{p['name']} {p['version']}: {p['license'] or 'see its text'}{'' if has else ' (it brings no text. By ' + (', '.join(p['authors']) or 'those that its page names') + ')'}")
        for file, text in has:
            same.setdefault(text, []).append(f"{p['name']} {p['version']} ({file})")
    print("\nThe Apache License 2.0 and the MIT licence are below. The Mozilla Public License 2.0 is at https://mozilla.org/MPL/2.0/")
    for text, who in same.items():
        print(f"\n{'=' * 100}\n{', '.join(who)}\n{'-' * 100}\n{text}")


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding="utf-8")  # also on Windows, which has another of its own
    main(*sys.argv[1:])
