#!/bin/sh
# Renders the mockup of #737 to design/ux with Firefox: design/mockup-737/shoot.sh
cd "$(dirname "$0")" || exit 1
for s in "" -light; do
  p=$(mktemp -d)
  firefox --headless --no-remote --profile "$p" --window-size 1426,1730 --screenshot "$PWD/../ux/737-health$s.png" "file://$PWD/index.html?$s" 2>/dev/null
  rm -r "$p"
done
