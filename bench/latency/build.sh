#!/usr/bin/env bash
# What bench/latency/measure.py needs: the server and the desk of this tree.
set -euo pipefail
cd "$(dirname "$0")/../.."
cargo build --release --locked -p ovdj-engine --features server,spotify
cmake -S clients/qt -B clients/qt/build -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build clients/qt/build --target ovdj-desktop
