#!/usr/bin/python3
"""The list of the packages in the kit's image (an SBOM, CycloneDX), and whether Fedora has mended a security hole in any of them (#665).

    podman run --rm -i IMAGE python3 - list < parts.py > ovdj-kit.cdx.json     the packages of the image that this runs in
    parts.py sources ovdj-kit.cdx.json FIRMWARE.txt                           where Fedora has the source of each: an address a line (#991).
                                                                              FIRMWARE.txt: make-card.sh's list of what starts the Pi
    parts.py check ovdj-kit.cdx.json                                          on a Fedora with dnf and python3-rpm; 1: there are some

The check needs only the list, so a release is looked through again as long as it is in use. It knows what Fedora has mended, and not a hole
that has no update yet. What is accepted, and why, is in accepted.toml beside this file. The engine's crates: deny.toml at the top."""

import datetime, json, pathlib, subprocess, sys, tomllib, urllib.parse, uuid

ACCEPTED = pathlib.Path(__file__).with_name("accepted.toml") if "__file__" in globals() else None
FIELDS = ("NAME", "EPOCHNUM", "VERSION", "RELEASE", "ARCH", "LICENSE", "SOURCERPM")


def listed(rpms, fedora, version, now):
    """The SBOM. rpms: what rpm says of each package, in the order of FIELDS"""
    parts = []
    for name, epoch, ver, rel, arch, licence, source in sorted(r for r in rpms if r[0] != "gpg-pubkey"):
        evr = f"{ver}-{rel}"
        more = {"arch": arch, "distro": f"fedora-{fedora}"} | ({"epoch": epoch} if epoch != "0" else {})
        parts.append({"type": "library", "bom-ref": f"{name}-{epoch}:{evr}.{arch}", "name": name, "version": evr, "licenses": [{"license": {"name": licence}}],
                      "purl": f"pkg:rpm/fedora/{urllib.parse.quote(name)}@{urllib.parse.quote(evr)}?{urllib.parse.urlencode(sorted(more.items()))}",
                      "properties": [{"name": "source", "value": source}]})
    return {"bomFormat": "CycloneDX", "specVersion": "1.6", "serialNumber": f"urn:uuid:{uuid.uuid4()}", "version": 1,
            "metadata": {"timestamp": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
                         "component": {"type": "operating-system", "bom-ref": "ovdj-kit", "name": "ovdj-kit", "version": version}},
            "components": parts}


def packages(bom):
    """{(name, arch): [(epoch, version, release)]}, and the Fedora they are of"""
    has, fedora = {}, set()
    for c in bom["components"]:
        more = dict(urllib.parse.parse_qsl(c["purl"].partition("?")[2]))
        ver, _, rel = c["version"].rpartition("-")
        has.setdefault((c["name"], more["arch"]), []).append((more.get("epoch", "0"), ver, rel))
        fedora.add(more["distro"].removeprefix("fedora-"))
    if len(fedora) != 1:
        sys.exit(f"this is no list of a Fedora image: {sorted(fedora)}")
    return has, fedora.pop()


def sources(bom, firmware=""):
    """The address of each package's source at Fedora. Ours is the repository's tag"""
    names = {p["value"] for c in bom["components"] for p in c["properties"] if p["name"] == "source"}
    names |= {line.rsplit(": ", 1)[-1].strip() for line in firmware.splitlines()}
    found = []
    for s in sorted(n for n in names if n.endswith(".src.rpm") and not n.startswith("ovdj-")):
        name, ver, rel = s.removesuffix(".src.rpm").rsplit("-", 2)
        found.append(f"https://kojipkgs.fedoraproject.org/packages/{name}/{ver}/{rel}/src/{urllib.parse.quote(s)}")
    return found


def split(nevra):
    """perl-Error-1:0.17032-1.fc45.noarch: its name, arch and (epoch, version, release)"""
    rest, _, arch = nevra.rpartition(".")
    rest, _, rel = rest.rpartition("-")
    name, _, ver = rest.rpartition("-")
    epoch, colon, ver = ver.rpartition(":")
    return name, arch, (epoch if colon else "0", ver, rel)


def holes(has, advisories, older):
    """[(advisory, [the packages it mends that are older here])]. older(a, b): is a before b"""
    found = []
    for a in advisories:
        if a["Type"] != "security":
            continue
        hit = set()
        for name, arch, evr in map(split, a["collections"]["packages"]):
            # with several of one name (kernels), the newest counts
            here = has.get((name, arch), [])
            if here and all(older(h, evr) for h in here):
                hit.add(name)
        if hit:
            found.append((a, sorted(hit)))
    return found


def judged(found, accepted, today):
    """The holes that count, and those with a reason that still holds"""
    for a in accepted:
        if not str(a.get("reason", "")).strip() or not isinstance(a.get("until"), datetime.date):
            sys.exit(f"accepted.toml: {a.get('id')} needs a reason, and until = a date")
    reasons = {a["id"]: a for a in accepted if today <= a["until"]}
    return [f for f in found if f[0]["Name"] not in reasons], [(f, reasons[f[0]["Name"]]["reason"]) for f in found if f[0]["Name"] in reasons]


def check(path):
    import rpm
    has, fedora = packages(json.loads(pathlib.Path(path).read_text()))
    arch = next(a for _, a in has if a != "noarch")
    asked = subprocess.run(["dnf", "-q", "--refresh", f"--releasever={fedora}", f"--forcearch={arch}", "advisory", "info", "--all", "--json"], check=True, stdout=subprocess.PIPE)
    advisories = json.loads(asked.stdout)
    # an empty answer is a fault, not a Fedora without holes
    if not any(a["Type"] == "security" for a in advisories):
        sys.exit("Fedora's list of security updates came back empty: nothing is checked")
    accepted = tomllib.loads(ACCEPTED.read_text()).get("accepted", [])
    count, known = judged(holes(has, advisories, lambda a, b: rpm.labelCompare(a, b) < 0), accepted, datetime.date.today())
    for (a, names), why in known:
        print(f"accepted: {a['Name']} ({', '.join(names)}): {why}")
    for a, names in count:
        print(f"{a['Name']} ({a['Severity']}): {', '.join(names)}\n    https://bodhi.fedoraproject.org/updates/{a['Name']}")
        for r in a["references"]:
            print(f"    {r['Title']}")
    print(f"{path}: {sum(map(len, has.values()))} packages of Fedora {fedora}, {len(count)} security updates missing, {len(known)} accepted")
    return 1 if count else 0


def main(args):
    if args == ["list"]:
        rpms = subprocess.run(["rpm", "-qa", "--qf", "\t".join(f"%{{{f}}}" for f in FIELDS) + "\n"], check=True, stdout=subprocess.PIPE, text=True).stdout
        fedora = subprocess.run(["rpm", "-E", "%{fedora}"], check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
        version = pathlib.Path("/usr/share/ovdj/kit/version").read_text().strip()
        json.dump(listed([l.split("\t") for l in rpms.splitlines()], fedora, version, datetime.datetime.now(datetime.timezone.utc)), sys.stdout, indent=1)
        return 0
    if len(args) in (2, 3) and args[0] == "sources":
        print("\n".join(sources(json.loads(pathlib.Path(args[1]).read_text()), *(pathlib.Path(a).read_text() for a in args[2:]))))
        return 0
    if len(args) == 2 and args[0] == "check":
        return check(args[1])
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
