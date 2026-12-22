#!/bin/sh
# Build the RCP server and the desktop client of this checkout for another Fedora release (the laptop),
# in a container, into dist/fcN-dev/ (bin/, share/ovdj/rcp-web). The build is kept in target-fcN/ and clients/qt/build-fcN/, so the next one is quick.
#   packaging/laptop-build.sh [44]
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
release=${1:-44}
img=localhost/puckspin-dev:fc$release
stamp=$root/dist/.image-fc$release
mkdir -p "$root/dist" "$HOME/.cargo/registry"
if ! podman image exists "$img" || [ "$root/packaging/puckspin.spec" -nt "$stamp" ] || [ "$root/packaging/Containerfile.dev" -nt "$stamp" ]; then
    podman build -q -t "$img" --build-arg release="$release" -f "$root/packaging/Containerfile.dev" "$root/packaging" >/dev/null
    touch "$stamp"
fi
podman run --rm --security-opt label=disable -v "$root:/src" -v "$HOME/.cargo/registry:/root/.cargo/registry" -w /src "$img" sh -euc "
    export CARGO_TARGET_DIR=/src/target-fc$release
    cargo build --release --locked --quiet -p ovdj --features server,sound,media,ovr,spotify
    cmake -S clients/qt -B clients/qt/build-fc$release -G Ninja -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF >/dev/null
    cmake --build clients/qt/build-fc$release >/dev/null
    out=dist/fc$release-dev
    rm -rf \$out && mkdir -p \$out/bin \$out/share/ovdj
    strip -o \$out/bin/ovdj target-fc$release/release/ovdj
    cp packaging/ovdj-start \$out/bin/
    cp rcp/default.example.toml \$out/share/ovdj/default.toml
    strip -o \$out/bin/puckspin clients/qt/build-fc$release/puckspin
    cp -r clients/rcp-web \$out/share/ovdj/rcp-web && rm -rf \$out/share/ovdj/rcp-web/dev
    cp assets/puckspin.svg \$out/share/ovdj/
"
git -C "$root" describe --always --dirty > "$root/dist/fc$release-dev/VERSION" 2>/dev/null || true
echo "built $root/dist/fc$release-dev ($(cat "$root/dist/fc$release-dev/VERSION" 2>/dev/null))"
