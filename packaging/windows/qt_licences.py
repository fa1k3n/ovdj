"""What others have written in the Qt that the installer carries, with their licences' texts (#1043).

    python packaging/windows/qt_licences.py FOLDER >packaging/windows/qt-LICENSES-others.txt

FOLDER has Qt's source of the version that the installer carries, unpacked: qtbase, qtdeclarative and qtsvg, from
https://download.qt.io/archive/qt/ (submodules). Run it again when that version changes: build.cmd stops until it is done.
"""
import json
import pathlib
import re
import sys

MODULES = ("qtbase", "qtdeclarative", "qtsvg")
# what is not in the installer: parts for other systems, for building Qt, and of Qt's modules that OV DJ Desktop does not use
NOT_HERE = ("cmake", "android", "gradle", "wasm", "wayland", "xcb", "cocoa", "forkfd", "pixman", "valgrind", "linux", "dbus", "sqlite", "tests", "examples")
NOT_HERE_NAMES = ("QEventDispatcher on macOS",)


def listed(v):
    return v if isinstance(v, list) else [v] if v else []


def parts(module):
    """Each part as (name, version, page, licence, copyright, its licence's texts)"""
    for f in sorted(module.rglob("qt_attribution.json")):
        if set(f.relative_to(module).parts) & set(NOT_HERE):
            continue
        for e in listed(json.loads(f.read_text(encoding="utf-8"), strict=False)):
            if e["Name"] in NOT_HERE_NAMES:
                continue
            files = [f.parent / x for x in listed(e.get("LicenseFile")) + listed(e.get("LicenseFiles"))]
            # one without a file of its own has the licence's text in Qt's own folder of them
            files = files or [module / "LICENSES" / f"{i}.txt" for i in re.split(r" (?:AND|OR|WITH) ", e["LicenseId"])]
            who = listed(e.get("Copyright")) + [(f.parent / x).read_text(encoding="utf-8", errors="replace") for x in listed(e.get("CopyrightFile"))]
            yield e["Name"], e.get("Version", ""), e.get("Homepage", ""), e["LicenseId"], "\n".join(who).strip(), [x.read_text(encoding="utf-8", errors="replace").strip() for x in files]


def main(folder):
    found = {m: sorted(pathlib.Path(folder).glob(f"{m}-everywhere-src-*")) for m in MODULES}
    versions = {d.name.rpartition("-")[2] for ds in found.values() for d in ds if d.is_dir()}
    if len(versions) != 1 or not all(found.values()):
        sys.exit(f"{folder} must have {', '.join(MODULES)} of one version, and has {found}")
    print(f"Qt {versions.pop()}: what others have written in it, and their licences, as Qt's source has them.\n")
    same, all_ = {}, []   # a text that many have is written once
    for m in MODULES:
        all_ += parts(found[m][0])
    for name, version, page, licence, who, texts in all_:
        print(" ".join(x for x in (name, version) if x) + f": {licence}" + (f", {page}" if page else ""))
        print("".join(f"    {line.strip()}\n" for line in who.splitlines() if line.strip()), end="")
        for t in texts:
            same.setdefault(t, []).append(name)
    for text, names in same.items():
        print(f"\n{'=' * 100}\n{', '.join(dict.fromkeys(names))}\n{'-' * 100}\n{text}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")  # the same on each system
    main(sys.argv[1])
