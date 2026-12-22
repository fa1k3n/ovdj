#!/bin/sh
# Check that a built Puckspin RPM holds what it should: the RCP server, the desktop client, the web screen (without its
# dev/ tools), the user service ovdj and the Stream Deck's udev rule.
#   packaging/check-rpm.sh dist/puckspin-0.1.0-1.fc45.x86_64.rpm
set -e
rpm=${1:?the RPM to check}
files=$(rpm -qlp "$rpm")
for f in /usr/bin/ovdj /usr/bin/puckspin /usr/libexec/ovdj/ovdj-start \
         /usr/share/ovdj/rcp-web/index.html /usr/share/ovdj/rcp-web/app.webmanifest /usr/share/ovdj/rcp-web/icons/touch-180.png /usr/share/ovdj/rcp-web/fonts/OFL.txt \
         /usr/share/ovdj/default.toml /usr/share/ovdj/gametypes/standard.json /usr/share/ovdj/gametypes/normal-match.json \
         /usr/share/ovdj/gametypes/f10-poolspel.json /usr/share/ovdj/rcp-web/gametypes/index.json \
         /usr/lib/systemd/user/ovdj.service /usr/lib/udev/rules.d/60-puckspin-streamdeck.rules; do
    echo "$files" | grep -qx "$f" || { echo "missing in $rpm: $f" >&2; exit 1; }
done
if echo "$files" | grep -q '^/usr/share/ovdj/rcp-web/dev'; then
    echo "the web screen's dev/ is in $rpm" >&2
    exit 1
fi
echo "$rpm: all there"
