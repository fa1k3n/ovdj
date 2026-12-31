#!/bin/sh
# Renders the mockup of #733 to design/ux with Firefox: design/mockup-733/shoot.sh
cd "$(dirname "$0")" || exit 1
for s in "" -light; do
  p=$(mktemp -d)
  firefox --headless --no-remote --profile "$p" --window-size 1426,1086 --screenshot "$PWD/../ux/733-spotify-box$s.png" "file://$PWD/index.html?$s" 2>/dev/null
  rm -r "$p"
done
