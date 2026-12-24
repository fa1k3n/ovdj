#!/bin/sh
# Build OV DJ Engine and OV DJ Desktop of this checkout for another Fedora release (the laptop),
# in a container, into dist/fcN-dev/ (bin/, share/ovdj/ovcp-web). The build is kept in target-fcN/ and clients/qt/build-fcN/, so the next one is quick.
#   packaging/laptop-build.sh [44]
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
release=${1:-44}
img=localhost/ovdj-dev:fc$release
stamp=$root/dist/.image-fc$release
mkdir -p "$root/dist" "$HOME/.cargo/registry"
if ! podman image exists "$img" || [ "$root/packaging/ovdj.spec" -nt "$stamp" ] || [ "$root/packaging/Containerfile.dev" -nt "$stamp" ]; then
    podman build -q -t "$img" --build-arg release="$release" -f "$root/packaging/Containerfile.dev" "$root/packaging" >/dev/null
    touch "$stamp"
fi
podman run --rm --security-opt label=disable -v "$root:/src" -v "$HOME/.cargo/registry:/root/.cargo/registry" -w /src "$img" sh -euc "
    export CARGO_TARGET_DIR=/src/target-fc$release
    cargo build --release --locked --quiet -p ovdj-engine --features server,sound,media,ovr,spotify,mcp
    cmake -S clients/qt -B clients/qt/build-fc$release -G Ninja -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF >/dev/null
    cmake --build clients/qt/build-fc$release >/dev/null
    out=dist/fc$release-dev
    rm -rf \$out && mkdir -p \$out/bin \$out/share/ovdj
    strip -o \$out/bin/ovdj-engine target-fc$release/release/ovdj-engine
    cp packaging/ovdj-engine-start \$out/bin/
    cp ovcp/default.example.toml \$out/share/ovdj/default.toml
    strip -o \$out/bin/ovdj-desktop clients/qt/build-fc$release/ovdj-desktop
    cp -r clients/ovcp-web \$out/share/ovdj/ovcp-web && rm -rf \$out/share/ovdj/ovcp-web/dev
    cp assets/ovdj.svg \$out/share/ovdj/
"
git -C "$root" describe --always --dirty > "$root/dist/fc$release-dev/VERSION" 2>/dev/null || true
echo "built $root/dist/fc$release-dev ($(cat "$root/dist/fc$release-dev/VERSION" 2>/dev/null))"
