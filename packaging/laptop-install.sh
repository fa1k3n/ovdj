#!/bin/sh
# Runs on the laptop, from the folder of a development build (~/.local/opt/puckspin-dev): makes the user services
# ovdj-dev (the RCP server and its web screen, playing through this computer's speakers,
# http://localhost:5271/) and puckspin-dev (the desktop client, on this desktop; its server is 127.0.0.1:5270
# unless Settings › Server says another) and a menu entry, then restarts them. No sudo.
# ovdj-dev takes the ports of a hand-made ovdj-preview service, which is stopped and disabled, and
# keeps its data folder (~/.local/share/ovdj). Its settings: ovdj-start.
#   laptop-install.sh [--no-client]
set -e
dest=$(cd "$(dirname "$0")" && pwd)
units=$HOME/.config/systemd/user
mkdir -p "$units" "$HOME/.local/share/applications"
cat > "$units/ovdj-dev.service" <<UNIT
[Unit]
Description=OV DJ server (RCP) and web screen (development build)
After=pipewire.service pipewire-pulse.service
Conflicts=ovdj.service ovdj-preview.service

[Service]
Environment=OVDJ=$dest/bin/ovdj OVDJ_WEB=$dest/share/ovdj/rcp-web
ExecStart=$dest/bin/ovdj-start --data %h/.local/share/ovdj
Restart=on-failure
UNIT
cat > "$units/puckspin-dev.service" <<UNIT
[Unit]
Description=Puckspin desktop client (development build)
After=ovdj-dev.service graphical-session.target

[Service]
ExecStart=$dest/bin/puckspin
UNIT
cat > "$HOME/.local/share/applications/puckspin-dev.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Puckspin (dev)
Comment=The development build of Puckspin, with its server on this computer
Exec=systemctl --user restart ovdj-dev puckspin-dev
Icon=$dest/share/ovdj/puckspin.svg
StartupWMClass=puckspin
Categories=AudioVideo;Audio;Player;
DESKTOP
# puckspin and ovdj on the PATH run this build, ahead of an installed package (~/.local/bin comes first)
mkdir -p "$HOME/.local/bin"
ln -sf "$dest/bin/puckspin" "$HOME/.local/bin/puckspin"
ln -sf "$dest/bin/ovdj" "$HOME/.local/bin/ovdj"
# the services, menu entry and links of the old name, RinkDJ (#136): stopped and taken away, so that the new ones get
# the ports. The settings and data move by themselves when ovdj and puckspin start.
for u in rinkdj-dev-desktop rinkdj-dev-rcp rinkdj-rcp-preview; do
    if systemctl --user cat "$u.service" >/dev/null 2>&1; then
        systemctl --user disable --now "$u.service" 2>/dev/null || systemctl --user stop "$u.service" || true
        rm -f "$units/$u.service" && echo "took away $u (RinkDJ is now Puckspin and OV DJ)"
    fi
done
rm -f "$HOME/.local/share/applications/rinkdj-dev.desktop" "$HOME/.local/bin/rinkdj-desktop" "$HOME/.local/bin/rinkdj-rcp"
systemctl --user daemon-reload
if systemctl --user cat ovdj-preview.service >/dev/null 2>&1; then
    systemctl --user disable --now ovdj-preview.service 2>/dev/null || systemctl --user stop ovdj-preview.service
    echo "stopped and disabled ovdj-preview: ovdj-dev takes its ports (5270, 5271)"
fi
systemctl --user restart ovdj-dev
[ "$1" = --no-client ] || systemctl --user restart puckspin-dev
echo "Puckspin $(cat "$dest/VERSION" 2>/dev/null) runs on $(hostname): RCP server 127.0.0.1:5270, web screen http://localhost:5271/"
