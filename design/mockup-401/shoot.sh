#!/bin/sh
# Renders the mockup's pictures to design/ux with Firefox: design/mockup-401/shoot.sh
cd "$(dirname "$0")" || exit 1
n=1
for s in ingame look songs sound ready ingameok gone phone; do
  size=1366,768; [ $s = phone ] && size=390,844
  p=$(mktemp -d)
  firefox --headless --no-remote --profile "$p" --window-size $size --screenshot "$PWD/../ux/401-0$n-$s.png" "file://$PWD/index.html?s=$s" 2>/dev/null
  rm -r "$p"; n=$((n+1))
done
