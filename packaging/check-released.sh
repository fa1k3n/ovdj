#!/bin/bash
# Is a vulnerability known in a release, since it was made (#665)? Every night in CI, or by hand on Fedora 45 with cargo-deny and python3-rpm:
#   packaging/check-released.sh v1.0.1
# Its crates are those of its tag, its packages those of the list that was published with it. The reasons are those of today.
set -euo pipefail
cd "$(dirname "$0")/.."
tag=$1 work=$(mktemp -d) bad=0
trap 'rm -rf "$work"' EXIT
git archive "$tag" | tar -x -C "$work" --one-top-level=src
cp deny.toml "$work/src/"
cargo deny --locked --manifest-path "$work/src/Cargo.toml" --workspace check advisories || bad=1
gh release download "$tag" --pattern 'ovdj-kit-*.cdx.json' --dir "$work"
for list in "$work"/ovdj-kit-*.cdx.json; do packaging/kit/image/parts.py check "$list" || bad=1; done
exit $bad
