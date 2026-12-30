#!/bin/sh
# Runs on the laptop, from the folder of a development build (~/.local/opt/ovdj-dev): makes the user services
# ovdj-engine-dev (OV DJ Engine and its web screen, playing through this computer's speakers,
# http://localhost:5271/) and ovdj-desktop-dev (OV DJ Desktop, on this desktop; its engine is 127.0.0.1:5270
# unless Setup › OV DJ Engine says another) and a menu entry, then restarts them. No sudo.
# The engine keeps its data folder (~/.local/share/ovdj). Its settings: ovdj-engine-start.
#   laptop-install.sh [--no-client]
set -e
dest=$(cd "$(dirname "$0")" && pwd)
units=$HOME/.config/systemd/user
apps=$HOME/.local/share/applications
mkdir -p "$units" "$apps"
# The services before #254 are stopped and disabled first: the new ones get the ports, and the app does not run while its
# settings move. They move by themselves when ovdj-desktop starts. The old files are left and named at the end.
was=
for u in puckspin-dev ovdj-dev ovdj-preview; do
    if systemctl --user cat "$u.service" >/dev/null 2>&1; then
        systemctl --user disable --now "$u.service" 2>/dev/null || systemctl --user stop "$u.service" || true
        echo "stopped $u: ovdj-engine-dev and ovdj-desktop-dev take its place"
        was="$was $units/$u.service"
    fi
done
# its menu entry is not shown any more
if [ -f "$apps/puckspin-dev.desktop" ]; then
    printf '[Desktop Entry]\nType=Application\nName=Puckspin (dev)\nExec=true\nNoDisplay=true\n' > "$apps/puckspin-dev.desktop"
    was="$was $apps/puckspin-dev.desktop"
fi
for f in "$HOME/.local/bin/puckspin" "$HOME/.local/bin/ovdj" "$HOME/.local/opt/puckspin-dev"; do
    if [ -e "$f" ] || [ -L "$f" ]; then was="$was $f"; fi
done
cat > "$units/ovdj-engine-dev.service" <<UNIT
[Unit]
Description=OV DJ Engine and its web screen (development build)
After=pipewire.service pipewire-pulse.service
Conflicts=ovdj-engine.service ovdj.service ovdj-dev.service ovdj-preview.service

[Service]
Environment=OVDJ=$dest/bin/ovdj-engine OVDJ_WEB=$dest/share/ovdj/ovcp-web
ExecStart=$dest/bin/ovdj-engine-start --data %h/.local/share/ovdj
Restart=on-failure
RestartSec=2
RestartPreventExitStatus=78
UNIT
cat > "$units/ovdj-desktop-dev.service" <<UNIT
[Unit]
Description=OV DJ Desktop (development build)
Conflicts=puckspin-dev.service
After=ovdj-engine-dev.service graphical-session.target

[Service]
ExecStart=$dest/bin/ovdj-desktop
UNIT
cat > "$apps/ovdj-desktop-dev.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=OV DJ Desktop (dev)
Comment=The development build of OV DJ Desktop, with its engine on this computer
Exec=systemctl --user restart ovdj-engine-dev ovdj-desktop-dev
Icon=$dest/share/ovdj/ovdj.svg
StartupWMClass=ovdj-desktop
Categories=AudioVideo;Audio;Player;
DESKTOP
# ovdj-desktop and ovdj-engine on the PATH run this build, ahead of an installed package (~/.local/bin comes first)
mkdir -p "$HOME/.local/bin"
ln -sf "$dest/bin/ovdj-desktop" "$HOME/.local/bin/ovdj-desktop"
ln -sf "$dest/bin/ovdj-engine" "$HOME/.local/bin/ovdj-engine"
# the services, menu entry and links of the old name, RinkDJ (#136): stopped and taken away, so that the new ones get
# the ports. The settings and data move by themselves when ovdj-engine and ovdj-desktop start.
for u in rinkdj-dev-desktop rinkdj-dev-rcp rinkdj-rcp-preview; do
    if systemctl --user cat "$u.service" >/dev/null 2>&1; then
        systemctl --user disable --now "$u.service" 2>/dev/null || systemctl --user stop "$u.service" || true
        rm -f "$units/$u.service" && echo "took away $u (RinkDJ is now OV DJ)"
    fi
done
rm -f "$HOME/.local/share/applications/rinkdj-dev.desktop" "$HOME/.local/bin/rinkdj-desktop" "$HOME/.local/bin/rinkdj-rcp"
systemctl --user daemon-reload
systemctl --user restart ovdj-engine-dev
[ "$1" = --no-client ] || systemctl --user restart ovdj-desktop-dev
echo "OV DJ $(cat "$dest/VERSION" 2>/dev/null) runs on $(hostname); the engine at 127.0.0.1:5270, its web screen at http://localhost:5271/"
if [ -n "$was" ]; then echo "Left from the old names, no longer used. Delete them when you like:"; for f in $was; do echo "  $f"; done; fi
