#!/bin/sh
# Check that a built RPM holds what it should: the RCP server, the web screen (without its dev/ tools) and the user
# service ovdj; puckspin also the desktop client and the Stream Deck's udev rule, and ovdj (the box alone, #146) neither.
#   packaging/check-rpm.sh dist/puckspin-0.1.0-1.fc45.x86_64.rpm
#   packaging/check-rpm.sh dist/ovdj-0.1.0-1.fc45.aarch64.rpm
set -e
rpm=${1:?the RPM to check}
files=$(rpm -qlp "$rpm")
desk='/usr/bin/puckspin /usr/lib/udev/rules.d/60-puckspin-streamdeck.rules /usr/share/applications/puckspin.desktop'
name=$(rpm -qp --qf '%{NAME}' "$rpm")
# the kit (#147) is a package of its own beside ovdj
if [ "$name" = ovdj-kit ]; then
    for f in /usr/bin/ovdj-kit /usr/share/ovdj/kit/kit.json /usr/share/ovdj/kit/music/goals/red-light.flac /usr/lib/firewalld/zones/ovdj.xml /usr/lib/systemd/system/ovdj-kit.socket /usr/lib/systemd/system/ovdj-kit@.service; do
        echo "$files" | grep -qx "$f" || { echo "missing in $rpm: $f" >&2; exit 1; }
    done
    echo "$rpm: all there"
    exit
fi
case $name in
    puckspin) want=$desk ;;
    ovdj) want= ;;
    *) echo "$rpm is neither puckspin nor ovdj" >&2; exit 1 ;;
esac
for f in $want /usr/bin/ovdj /usr/libexec/ovdj/ovdj-start \
         /usr/share/ovdj/rcp-web/index.html /usr/share/ovdj/rcp-web/app.webmanifest /usr/share/ovdj/rcp-web/icons/touch-180.png /usr/share/ovdj/rcp-web/fonts/OFL.txt \
         /usr/share/ovdj/default.toml /usr/share/ovdj/gametypes/standard.json /usr/share/ovdj/gametypes/normal-match.json \
         /usr/share/ovdj/gametypes/f10-poolspel.json /usr/share/ovdj/rcp-web/gametypes/index.json \
         /usr/lib/systemd/user/ovdj.service; do
    echo "$files" | grep -qx "$f" || { echo "missing in $rpm: $f" >&2; exit 1; }
done
if echo "$files" | grep -q '^/usr/share/ovdj/rcp-web/dev'; then
    echo "the web screen's dev/ is in $rpm" >&2
    exit 1
fi
if [ "$name" = ovdj ] && echo "$files" | grep -q '^/usr/share/ovdj/kit'; then
    echo "the kit is in $rpm" >&2
    exit 1
fi
if [ "$name" = ovdj ] && { echo "$files" | grep -qE '^/usr/(bin|share/applications|share/icons|lib/udev)/.*puckspin' || rpm -qp --requires "$rpm" | grep -qi qt6; }; then
    echo "the desk is in $rpm" >&2
    exit 1
fi
echo "$rpm: all there"
