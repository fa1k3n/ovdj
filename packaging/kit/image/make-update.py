#!/usr/bin/python3
"""Makes the file that updates a kit (#490).

    packaging/kit/image/make-update.py --channel nightly --key KEY.pem --version 1.0.0.20270101 --arch aarch64 OCI_FOLDER OUT.ovdj-update
    packaging/kit/image/make-update.py --channel release --commit SHA --version 1.0.1 --arch aarch64 OCI_FOLDER OUT.unsigned

    packaging/kit/image/make-update.py --channel own --key KEY.pem --version 1.0.1.1 --arch aarch64 OCI_FOLDER OUT.ovdj-update

OCI_FOLDER is the kit's image as `podman save --format oci-dir` writes it. KEY.pem is an Ed25519 key. Without a key the place of
the signature is left empty, for packaging/release.py: a release is signed on its owner's computer, and never here (docs/release.md).
`own` is for a kit that has the public half of your own key (YOUR-OWN.md). The file is a plain tar: `manifest`, `manifest.sig`, and then the image's files. The manifest names each of them with its size and
SHA-256, so its signature is for all of them; ovdj-update on the kit takes nothing that it does not name."""

import argparse, hashlib, io, os, subprocess, tarfile, tempfile

KIND = "ovdj-kit-update 1"
SIGNATURE = 64  # bytes; every Ed25519 signature is that long


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--channel", required=True, choices=("release", "nightly", "own"))
    p.add_argument("--key")
    p.add_argument("--version", required=True)
    p.add_argument("--arch", required=True)
    p.add_argument("--commit", default="unknown")
    p.add_argument("oci")
    p.add_argument("out")
    a = p.parse_args()
    files = sorted(os.path.relpath(os.path.join(d, f), a.oci) for d, _, fs in os.walk(a.oci) for f in fs)
    lines = [KIND, f"channel {a.channel}", f"version {a.version}", f"arch {a.arch}", f"commit {a.commit}"]
    for f in files:
        with open(os.path.join(a.oci, f), "rb") as h:
            lines.append(f"file {hashlib.file_digest(h, 'sha256').hexdigest()} {os.path.getsize(h.name)} {f}")
    manifest, sig = ("\n".join(lines) + "\n").encode(), bytes(SIGNATURE)
    if a.key:
        with tempfile.NamedTemporaryFile() as m:
            m.write(manifest)
            m.flush()
            sig = subprocess.run(["openssl", "pkeyutl", "-sign", "-inkey", a.key, "-rawin", "-in", m.name], check=True, stdout=subprocess.PIPE).stdout
    # plain heads only: the kit reads no others
    with tarfile.open(a.out, "w", format=tarfile.USTAR_FORMAT) as t:
        for name, data in (("manifest", manifest), ("manifest.sig", sig)):
            i = tarfile.TarInfo(name)
            i.size = len(data)
            t.addfile(i, io.BytesIO(data))
        for f in files:
            i = tarfile.TarInfo(f)
            i.size = os.path.getsize(os.path.join(a.oci, f))
            with open(os.path.join(a.oci, f), "rb") as h:
                t.addfile(i, h)


main()
