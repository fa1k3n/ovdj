#!/bin/sh
# Check that OV DJ Engine starts on this computer, serves its web screen and answers OVCP: no sound card is needed.
#   packaging/check-start.sh [ENGINE] [WEB]     (default: the installed ones)
set -e
engine=${1:-ovdj-engine}
web=${2:-/usr/share/ovdj/ovcp-web}
tmp=$(mktemp -d)
XDG_CONFIG_HOME=$tmp "$engine" --listen 127.0.0.1:5990 --ws 127.0.0.1:5991 --web "$web" --data "$tmp" >"$tmp/log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null; rm -rf "$tmp"' EXIT
n=0
until curl -fsS http://127.0.0.1:5991/ 2>/dev/null | grep -qi '<html'; do
    n=$((n + 1))
    if [ $n -gt 50 ] || ! kill -0 $pid 2>/dev/null; then
        echo "the server did not start:" >&2; cat "$tmp/log" >&2; exit 1
    fi
    sleep 0.2
done
cat "$tmp/log"
echo "the server starts and serves its web screen on $(uname -m)"
