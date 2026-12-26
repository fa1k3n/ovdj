#!/bin/sh
# Renders the #490 mockup to design/ux/490-*.png. CHROMIUM is the browser (a headless shell will do).
cd "$(dirname "$0")"
shot() { "$CHROMIUM" --no-sandbox --hide-scrollbars --allow-file-access-from-files --window-size="$2" --screenshot="$PWD/../ux/490-$1.png" "file://$PWD/index.html?$3" 2>/dev/null; }
shot ready 1366,768 's=ready&notice'
shot waiting-light 1366,768 's=waiting&light'
shot states 1000,1160 's=all'
