#!/bin/sh
# Build the OV DJ RPMs for a Fedora release in a container: packaging/build-rpm.sh [44|45 ...]
# The RPMs end up in dist/. Needs podman, not root. On an aarch64 computer: the box alone (ovdj-engine).
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$root/dist"
for release in "${@:-44}"; do
    podman run --rm --security-opt label=disable -v "$root:/src:ro" -v "$root/dist:/out" \
        "registry.fedoraproject.org/fedora:$release" sh -euc '
        dnf -y -q install rpm-build dnf-plugins-core >/dev/null
        dnf -y -q builddep /src/packaging/ovdj.spec >/dev/null
        /src/packaging/rpmbuild-here.sh /out'
done
ls -l "$root"/dist/*.rpm
