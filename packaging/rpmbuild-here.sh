#!/bin/sh
# Build the Puckspin RPMs on this machine, with its build dependencies installed (dnf builddep packaging/puckspin.spec).
#   packaging/rpmbuild-here.sh [OUTDIR] [NIGHTLY]
# NIGHTLY, such as 20261219git1a2b3c4, makes a nightly release number (0.NIGHTLY), older than the next real release.
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
out=$(mkdir -p "${1:-$root/dist}" && cd "${1:-$root/dist}" && pwd)
nightly=$2
version=$(sed -n 's/^Version: *//p' "$root/packaging/puckspin.spec")
top=$(mktemp -d)
mkdir -p "$top/SOURCES"
tar -C "$root" --exclude=./target --exclude='./target-*' --exclude=./dist --exclude=./.git --exclude='./clients/qt/build*' \
    --exclude=.venv --exclude=results --exclude=./design/ux \
    --transform "s|^\.|puckspin-$version|" -czf "$top/SOURCES/puckspin-$version.tar.gz" .
if [ -n "$nightly" ]; then
    rpmbuild -ba --define "_topdir $top" --define "nightly $nightly" "$root/packaging/puckspin.spec"
else
    rpmbuild -ba --define "_topdir $top" "$root/packaging/puckspin.spec"
fi
cp "$top"/RPMS/*/*.rpm "$top"/SRPMS/*.rpm "$out/"
rm -rf "$top"
