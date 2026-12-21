#!/bin/sh
# Runs on the laptop, from the folder of a development build (~/.local/opt/rinkdj-dev): makes the user services
# rinkdj-dev-rcp (the RCP server and its web screen, playing through this computer's speakers,
# http://localhost:5271/) and rinkdj-dev-desktop (the desktop client, on this desktop; its server is 127.0.0.1:5270
# unless Settings › Server says another) and a menu entry, then restarts them. No sudo.
# rinkdj-dev-rcp takes the ports of a hand-made rinkdj-rcp-preview service, which is stopped and disabled, and
# keeps its data folder (~/.local/share/rinkdj-rcp). Its settings: rinkdj-rcp-start.
# The old engine is gone (#23): an earlier build's rinkdj-dev-engine service and rinkdj-engine link are removed.
#   laptop-install.sh [--no-client]
set -e
dest=$(cd "$(dirname "$0")" && pwd)
units=$HOME/.config/systemd/user
mkdir -p "$units" "$HOME/.local/share/applications"
if [ -f "$units/rinkdj-dev-engine.service" ]; then
    systemctl --user disable --now rinkdj-dev-engine.service 2>/dev/null || systemctl --user stop rinkdj-dev-engine.service 2>/dev/null || true
    rm -f "$units/rinkdj-dev-engine.service"
    echo "stopped and removed rinkdj-dev-engine: the old engine is gone, rinkdj-dev-rcp plays now"
fi
rm -f "$HOME/.local/bin/rinkdj-engine"
cat > "$units/rinkdj-dev-rcp.service" <<UNIT
[Unit]
Description=RinkDJ server (RCP) and web screen (development build)
After=pipewire.service pipewire-pulse.service
Conflicts=rinkdj-rcp.service rinkdj-rcp-preview.service

[Service]
Environment=RINKDJ_RCP=$dest/bin/rinkdj-rcp RINKDJ_RCP_WEB=$dest/share/rinkdj/rcp-web
ExecStart=$dest/bin/rinkdj-rcp-start --data %h/.local/share/rinkdj-rcp
Restart=on-failure
UNIT
cat > "$units/rinkdj-dev-desktop.service" <<UNIT
[Unit]
Description=RinkDJ desktop client (development build)
After=rinkdj-dev-rcp.service graphical-session.target

[Service]
ExecStart=$dest/bin/rinkdj-desktop
UNIT
cat > "$HOME/.local/share/applications/rinkdj-dev.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=RinkDJ (dev)
Comment=The development build of RinkDJ, with its server on this computer
Exec=systemctl --user restart rinkdj-dev-rcp rinkdj-dev-desktop
Icon=$dest/share/rinkdj/rinkdj.svg
Categories=AudioVideo;Audio;Player;
DESKTOP
# rinkdj-desktop and rinkdj-rcp on the PATH run this build, ahead of an installed package (~/.local/bin comes first)
mkdir -p "$HOME/.local/bin"
ln -sf "$dest/bin/rinkdj-desktop" "$HOME/.local/bin/rinkdj-desktop"
ln -sf "$dest/bin/rinkdj-rcp" "$HOME/.local/bin/rinkdj-rcp"
systemctl --user daemon-reload
if systemctl --user cat rinkdj-rcp-preview.service >/dev/null 2>&1; then
    systemctl --user disable --now rinkdj-rcp-preview.service 2>/dev/null || systemctl --user stop rinkdj-rcp-preview.service
    echo "stopped and disabled rinkdj-rcp-preview: rinkdj-dev-rcp takes its ports (5270, 5271)"
fi
systemctl --user restart rinkdj-dev-rcp
[ "$1" = --no-client ] || systemctl --user restart rinkdj-dev-desktop
echo "RinkDJ $(cat "$dest/VERSION" 2>/dev/null) runs on $(hostname): RCP server 127.0.0.1:5270, web screen http://localhost:5271/"
