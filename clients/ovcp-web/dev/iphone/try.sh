#!/bin/sh
# Does an iPhone take OVCP over a certificate that Engine made itself (#664)? This starts a real Engine for the test, beside the one that may
# run already, with a page that says Yes or No. It plays nothing, and everything it makes is gone when it ends.
#
#   clients/ovcp-web/dev/iphone/try.sh [ENGINE]
#
# 1. Run it on a computer on the same network as the phone. ENGINE is the program, else target/release/ovdj-engine, else the installed one.
# 2. On the iPhone, open in Safari the address it says, and go past the warning: Show Details, then "visit this website".
# 3. The page says Yes or No. Close the page, open it again, and look once more. Do the same in Chrome if the phone has it.
# 4. Write on #664 what it said, and the iPhone's version (Settings > General > About). Ctrl-C ends the test.
set -e
here=$(cd "$(dirname "$0")" && pwd)
engine=${1:-$here/../../../../target/release/ovdj-engine}
[ -x "$engine" ] || engine=$(command -v ovdj-engine) || { echo "No Engine: cargo build --release -p ovdj-engine --features server" >&2; exit 1; }
address=$(ip -4 route get 192.0.2.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p')
[ -n "$address" ] || { echo "This computer is on no network" >&2; exit 1; }
port=${PORT:-8443}
tmp=$(mktemp -d)
trap 'kill $pid 2>/dev/null; rm -rf "$tmp"' EXIT
trap 'exit 0' INT TERM
: > "$tmp/default.toml"
mkdir "$tmp/web"
cp "$here/index.html" "$tmp/web/"
OVDJ_PIN_IN_LOG=no OVDJ_SECURE="tcp=127.0.0.1:$((port + 1)),web=$address:$port" "$engine" --config "$tmp/default.toml" --data "$tmp/data" \
    --scripts "$tmp/scripts" --listen "127.0.0.1:$((port + 2))" --ws "127.0.0.1:$((port + 3))" --web "$tmp/web" > "$tmp/log" 2>&1 &
pid=$!
sleep 1
kill -0 $pid 2>/dev/null || { cat "$tmp/log" >&2; exit 1; }
echo "On the iPhone, in Safari:  https://$address:$port"
echo "If it does not load at all, this computer's firewall may be in the way:  sudo firewall-cmd --add-port=$port/tcp"
wait $pid
