#!/bin/sh
# Runs on the development machine: build this checkout for the laptop's Fedora, copy it to the laptop's
# ~/.local/opt/rinkdj-dev and start it there: the RCP server with its web screen (rinkdj-dev-rcp, on the laptop's
# speakers, http://localhost:5271/; it replaces a rinkdj-rcp-preview service) and the desktop client (rinkdj-dev-desktop).
# An old build's rinkdj-dev-engine is stopped and removed (#23).
# The laptop needs sshd and this machine's key; RINKDJ_LAPTOP names it (default: laptop, from ~/.ssh/config).
#   packaging/laptop-deploy.sh [--no-client]
#   packaging/laptop-deploy.sh --stop      stops them all on the laptop
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
laptop=${RINKDJ_LAPTOP:-laptop}
if [ "$1" = --stop ]; then
    exec ssh "$laptop" systemctl --user stop rinkdj-dev-desktop rinkdj-dev-rcp
fi
rel=$(ssh -o BatchMode=yes -o ConnectTimeout=5 "$laptop" "rpm -E %fedora") || {
    echo "Cannot reach the laptop as $laptop over ssh. On the laptop: sudo systemctl enable --now sshd, and add this machine's key." >&2
    exit 1
}
"$root/packaging/laptop-build.sh" "$rel"
cp "$root/packaging/laptop-install.sh" "$root/dist/fc$rel-dev/"
ssh "$laptop" "mkdir -p .local/opt/rinkdj-dev"
rsync -a --delete "$root/dist/fc$rel-dev/" "$laptop:.local/opt/rinkdj-dev/"
ssh "$laptop" ".local/opt/rinkdj-dev/laptop-install.sh $*"
