#!/bin/sh
# Build the engine, the RCP server, the desktop client and its Stream Deck helper of this checkout for another Fedora release (the laptop),
# in a container, into dist/fcN-dev/ (bin/, share/rinkdj/web, share/rinkdj/rcp-web). The build is kept in target-fcN/ and clients/qt/build-fcN/, so the next one is quick.
#   packaging/laptop-build.sh [44]
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
release=${1:-44}
img=localhost/rinkdj-dev:fc$release
stamp=$root/dist/.image-fc$release
mkdir -p "$root/dist" "$HOME/.cargo/registry"
if ! podman image exists "$img" || [ "$root/packaging/rinkdj.spec" -nt "$stamp" ] || [ "$root/packaging/Containerfile.dev" -nt "$stamp" ]; then
    podman build -q -t "$img" --build-arg release="$release" -f "$root/packaging/Containerfile.dev" "$root/packaging" >/dev/null
    touch "$stamp"
fi
podman run --rm --security-opt label=disable -v "$root:/src" -v "$HOME/.cargo/registry:/root/.cargo/registry" -w /src "$img" sh -euc "
    export CARGO_TARGET_DIR=/src/target-fc$release
    cargo build --release --locked --quiet
    cargo build --release --locked --quiet -p rinkdj-rcp --features server,sound,media,ovr,spotify
    cmake -S clients/qt -B clients/qt/build-fc$release -G Ninja -DCMAKE_BUILD_TYPE=Release -DBUILD_TESTING=OFF >/dev/null
    cmake --build clients/qt/build-fc$release >/dev/null
    out=dist/fc$release-dev
    rm -rf \$out && mkdir -p \$out/bin \$out/share/rinkdj
    strip -o \$out/bin/rinkdj-engine target-fc$release/release/rinkdj-engine
    strip -o \$out/bin/rinkdj-deck target-fc$release/release/rinkdj-deck
    strip -o \$out/bin/rinkdj-rcp target-fc$release/release/rinkdj-rcp
    cp packaging/rinkdj-rcp-start \$out/bin/
    cp rcp/default.example.toml \$out/share/rinkdj/default.toml
    strip -o \$out/bin/rinkdj-desktop clients/qt/build-fc$release/rinkdj-desktop
    cp -r clients/web \$out/share/rinkdj/web
    cp -r clients/rcp-web \$out/share/rinkdj/rcp-web && rm -rf \$out/share/rinkdj/rcp-web/dev
    cp assets/rinkdj.svg \$out/share/rinkdj/
"
git -C "$root" describe --always --dirty > "$root/dist/fc$release-dev/VERSION" 2>/dev/null || true
echo "built $root/dist/fc$release-dev ($(cat "$root/dist/fc$release-dev/VERSION" 2>/dev/null))"
