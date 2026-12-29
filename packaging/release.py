#!/usr/bin/python3
"""Signs a release's update for the kit (#490), on its owner's own computer. All the steps of a release: docs/release.md.

    packaging/release.py key KEY.pem                 once: make the release key, with a password, and put its public half in the repo
    packaging/release.py nightly-key                 once: make the key of the nightly builds, and give it to GitHub as a secret
    packaging/release.py sign --key KEY.pem FILE     look through what GitHub built, and sign it: 1.0.1.unsigned becomes 1.0.1.ovdj-update

Nothing is signed that is not a release, that is damaged, or that was not built from the commit its tag names here."""

import argparse, importlib.machinery, importlib.util, os, pathlib, re, subprocess, sys, tempfile

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[1]
IMAGE = ROOT / "packaging/kit/image/files/usr"
PUBLIC = pathlib.Path(os.environ.get("OVDJ_UPDATE_KEYS", IMAGE / "share/ovdj/kit/keys")) / "release.pem"
NIGHTLY = PUBLIC.with_name("nightly.pem")
REPO = pathlib.Path(os.environ.get("OVDJ_RELEASE_REPO", ROOT))
os.environ["OVDJ_UPDATE_KEYS"] = str(PUBLIC.parent)

# the kit's own reader: what is looked through here is what the kit will see
loader = importlib.machinery.SourceFileLoader("ovdj_update", str(IMAGE / "libexec/ovdj/ovdj-update"))
kit = importlib.util.module_from_spec(importlib.util.spec_from_loader("ovdj_update", loader))
loader.exec_module(kit)


def openssl(*args):
    return subprocess.run(["openssl", *map(str, args)], check=True, stdout=subprocess.PIPE).stdout


def key(at):
    if os.path.exists(at) or PUBLIC.exists():
        sys.exit(f"there is a key already ({at if os.path.exists(at) else PUBLIC}). With another one, every kit made before needs a new SD card")
    if at.resolve().is_relative_to(ROOT):
        sys.exit("the key must not be in the repository: keep it apart, as in docs/release.md (~/.ovdj-keys)")
    os.umask(0o077)
    openssl("genpkey", "-algorithm", "ed25519", "-aes-256-cbc", "-out", at)
    public = openssl("pkey", "-in", at, "-pubout")
    os.umask(0o022)
    PUBLIC.parent.mkdir(parents=True, exist_ok=True)
    PUBLIC.write_bytes(public)
    print(f"The key is {at}. Copy it to a second place that is not on a network, and keep its password elsewhere.\nCommit {PUBLIC}: it is the public half.")


def nightly_key():
    """It is written nowhere here: GitHub has the only copy. Another one is made the same way; kits that follow nightly builds get its
    public half with the next release."""
    secret = openssl("genpkey", "-algorithm", "ed25519")
    public = subprocess.run(["openssl", "pkey", "-pubout"], input=secret, check=True, stdout=subprocess.PIPE).stdout
    if subprocess.run(["gh", "secret", "set", "NIGHTLY_UPDATE_KEY"], input=secret, cwd=ROOT).returncode:
        sys.exit("GitHub did not take the key: only an admin of the repository may set a secret (gh auth status)")
    NIGHTLY.parent.mkdir(parents=True, exist_ok=True)
    NIGHTLY.write_bytes(public)
    print(f"GitHub has the nightly key. Commit {NIGHTLY}: it is the public half.")


def sign(private, file):
    if file.suffix != ".unsigned":
        sys.exit("the file that GitHub built ends with .unsigned")
    if not PUBLIC.exists():
        sys.exit(f"there is no {PUBLIC}: packaging/release.py key")
    with kit.opened(file) as f:
        manifest = kit.small(f, "manifest")
        place = f.tell() + 512
        if len(kit.small(f, "manifest.sig")) != 64:
            raise kit.No("damaged")
        head, files = kit.listed(manifest)
        if head["channel"] != "release" or not re.fullmatch(r"\d+(\.\d+){1,2}", head["version"]):
            sys.exit(f"this is not a release: {head['channel']} {head['version']}")
        print("Looking through the file …", flush=True)
        kit.contents(f, files)
    tag = f"v{head['version']}"
    at = subprocess.run(["git", "-C", REPO, "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}^{{commit}}"], capture_output=True, text=True).stdout.strip()
    if at != head["commit"]:
        sys.exit(f"it was built from {head['commit']}, and the tag {tag} here is {at or 'not there: git fetch --tags'}")
    print(f"OV DJ kit {head['version']} for {head['arch']}, built from {at} ({tag})")
    if input(f"Write {head['version']} to sign it: ").strip() != head["version"]:
        sys.exit("not signed")
    with tempfile.NamedTemporaryFile() as m:
        m.write(manifest)
        m.flush()
        sig = openssl("pkeyutl", "-sign", "-inkey", private, "-rawin", "-in", m.name)
    if kit.signed(manifest, sig) != "release":
        sys.exit(f"that is not the key whose public half is {PUBLIC}: not signed")
    with open(file, "r+b") as f:
        f.seek(place)
        f.write(sig)
    out = file.with_suffix(".ovdj-update")
    file.rename(out)
    print(f"{out}\n{kit.check(out)}")


p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
sub = p.add_subparsers(dest="do", required=True)
sub.add_parser("key").add_argument("at", type=pathlib.Path)
sub.add_parser("nightly-key")
s = sub.add_parser("sign")
s.add_argument("--key", required=True, type=pathlib.Path)
s.add_argument("file", type=pathlib.Path)
a = p.parse_args()
try:
    {"key": lambda: key(a.at), "nightly-key": nightly_key, "sign": lambda: sign(a.key, a.file)}[a.do]()
except (kit.No, ValueError, KeyError, kit.tarfile.TarError) as e:
    sys.exit(f"not signed: {e}")
except subprocess.CalledProcessError:
    sys.exit("openssl did not do it")
