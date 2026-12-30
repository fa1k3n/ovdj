#!/bin/sh
# Renders the mockup of #732 to design/ux with Firefox: design/mockup-732/shoot.sh
cd "$(dirname "$0")" || exit 1
for s in "" -light; do
  p=$(mktemp -d)
  firefox --headless --no-remote --profile "$p" --window-size 1426,1390 --screenshot "$PWD/../ux/732-pin-dialog$s.png" "file://$PWD/index.html?$s" 2>/dev/null
  rm -r "$p"
done
