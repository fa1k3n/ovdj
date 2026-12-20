#!/bin/sh
# Runs on the laptop, from the folder of a development build (~/.local/opt/rinkdj-dev): makes the user services
# rinkdj-dev-engine (the engine, playing through this computer's speakers) and rinkdj-dev-desktop (the desktop
# client, on this desktop), and a menu entry, then restarts them. No sudo.
#   laptop-install.sh [--no-client]
set -e
dest=$(cd "$(dirname "$0")" && pwd)
units=$HOME/.config/systemd/user
mkdir -p "$units" "$HOME/.local/share/applications"
cat > "$units/rinkdj-dev-engine.service" <<UNIT
[Unit]
Description=RinkDJ engine (development build)
Conflicts=rinkdj-engine.service

[Service]
ExecStart=$dest/bin/rinkdj-engine --web $dest/share/rinkdj/web
Restart=on-failure
UNIT
cat > "$units/rinkdj-dev-desktop.service" <<UNIT
[Unit]
Description=RinkDJ desktop client (development build)
After=rinkdj-dev-engine.service graphical-session.target

[Service]
ExecStart=$dest/bin/rinkdj-desktop --engine localhost
UNIT
cat > "$HOME/.local/share/applications/rinkdj-dev.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=RinkDJ (dev)
Comment=The development build of RinkDJ, with its engine on this computer
Exec=systemctl --user restart rinkdj-dev-engine rinkdj-dev-desktop
Icon=$dest/share/rinkdj/rinkdj.svg
Categories=AudioVideo;Audio;Player;
DESKTOP
# rinkdj-desktop and rinkdj-engine on the PATH run this build, ahead of an installed package (~/.local/bin comes first)
mkdir -p "$HOME/.local/bin"
ln -sf "$dest/bin/rinkdj-desktop" "$HOME/.local/bin/rinkdj-desktop"
ln -sf "$dest/bin/rinkdj-engine" "$HOME/.local/bin/rinkdj-engine"
systemctl --user daemon-reload
systemctl --user restart rinkdj-dev-engine
[ "$1" = --no-client ] || systemctl --user restart rinkdj-dev-desktop
echo "RinkDJ $(cat "$dest/VERSION" 2>/dev/null) runs on $(hostname): engine ws://localhost:7878, web client http://localhost:7878/"
