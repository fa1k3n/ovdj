#!/bin/sh
# Runs on the development machine: build this checkout for the laptop's Fedora, copy it to the laptop's
# ~/.local/opt/ovdj-dev and start it there: OV DJ Engine with its web screen (ovdj-engine-dev, on the laptop's
# speakers, http://localhost:5271/) and OV DJ Desktop (ovdj-desktop-dev). A laptop with the names before #254 is moved
# over by laptop-install.sh. The laptop needs sshd and this machine's key; OVDJ_LAPTOP names it (default: laptop, from
# ~/.ssh/config; its old name, PUCKSPIN_LAPTOP, still works).
#   packaging/laptop-deploy.sh [--no-client]
#   packaging/laptop-deploy.sh --stop      stops them all on the laptop
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
laptop=${OVDJ_LAPTOP:-${PUCKSPIN_LAPTOP:-laptop}}
if [ "$1" = --stop ]; then
    exec ssh "$laptop" systemctl --user stop ovdj-desktop-dev ovdj-engine-dev
fi
rel=$(ssh -o BatchMode=yes -o ConnectTimeout=5 "$laptop" "rpm -E %fedora") || {
    echo "Cannot reach the laptop as $laptop over ssh. On the laptop: sudo systemctl enable --now sshd, and add this machine's key." >&2
    exit 1
}
"$root/packaging/laptop-build.sh" "$rel"
cp "$root/packaging/laptop-install.sh" "$root/dist/fc$rel-dev/"
ssh "$laptop" "mkdir -p .local/opt/ovdj-dev"
rsync -a --delete "$root/dist/fc$rel-dev/" "$laptop:.local/opt/ovdj-dev/"
ssh "$laptop" ".local/opt/ovdj-dev/laptop-install.sh $*"
