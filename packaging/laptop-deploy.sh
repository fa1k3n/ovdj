#!/bin/sh
# Runs on the development machine: build this checkout for the laptop's Fedora, copy it to the laptop's
# ~/.local/opt/puckspin-dev and start it there: the RCP server with its web screen (ovdj-dev, on the laptop's
# speakers, http://localhost:5271/; it replaces an ovdj-preview service) and the desktop client (puckspin-dev).
# The laptop needs sshd and this machine's key; PUCKSPIN_LAPTOP names it (default: laptop, from ~/.ssh/config).
#   packaging/laptop-deploy.sh [--no-client]
#   packaging/laptop-deploy.sh --stop      stops them all on the laptop
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
laptop=${PUCKSPIN_LAPTOP:-laptop}
if [ "$1" = --stop ]; then
    exec ssh "$laptop" systemctl --user stop puckspin-dev ovdj-dev rinkdj-dev-desktop rinkdj-dev-rcp
fi
rel=$(ssh -o BatchMode=yes -o ConnectTimeout=5 "$laptop" "rpm -E %fedora") || {
    echo "Cannot reach the laptop as $laptop over ssh. On the laptop: sudo systemctl enable --now sshd, and add this machine's key." >&2
    exit 1
}
"$root/packaging/laptop-build.sh" "$rel"
cp "$root/packaging/laptop-install.sh" "$root/dist/fc$rel-dev/"
ssh "$laptop" "mkdir -p .local/opt/puckspin-dev"
rsync -a --delete "$root/dist/fc$rel-dev/" "$laptop:.local/opt/puckspin-dev/"
ssh "$laptop" ".local/opt/puckspin-dev/laptop-install.sh $*"
