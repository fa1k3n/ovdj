#!/bin/sh
# Check that a built RinkDJ RPM holds what it should: the RCP server, the desktop client and its Stream Deck helper,
# the web screen (without its dev/ tools) and the user service rinkdj-rcp; and nothing of the old engine (#23).
#   packaging/check-rpm.sh dist/rinkdj-0.1.0-1.fc45.x86_64.rpm
set -e
rpm=${1:?the RPM to check}
files=$(rpm -qlp "$rpm")
for f in /usr/bin/rinkdj-rcp /usr/bin/rinkdj-desktop /usr/bin/rinkdj-deck /usr/libexec/rinkdj/rinkdj-rcp-start \
         /usr/share/rinkdj/rcp-web/index.html /usr/share/rinkdj/rcp-web/fonts/OFL.txt \
         /usr/share/rinkdj/default.toml /usr/share/rinkdj/gametypes/standard.json /usr/share/rinkdj/gametypes/normal-match.json \
         /usr/share/rinkdj/gametypes/f10-poolspel.json /usr/share/rinkdj/rcp-web/gametypes/index.json \
         /usr/lib/systemd/user/rinkdj-rcp.service; do
    echo "$files" | grep -qx "$f" || { echo "missing in $rpm: $f" >&2; exit 1; }
done
if echo "$files" | grep -q '^/usr/share/rinkdj/rcp-web/dev'; then
    echo "the web screen's dev/ is in $rpm" >&2
    exit 1
fi
for f in /usr/bin/rinkdj-engine /usr/lib/systemd/user/rinkdj-engine.service /usr/share/rinkdj/web; do
    if echo "$files" | grep -qx "$f"; then
        echo "the old engine's $f is in $rpm" >&2
        exit 1
    fi
done
echo "$rpm: all there"
