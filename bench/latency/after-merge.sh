#!/usr/bin/env bash
# Measures main when it has something new that can change the latency, and adds the rows to the branch latency-results, with a
# pull request for them (#274). For a computer that is left alone at night; it does nothing while the computer is busy.
#
#     bench/latency/after-merge.sh HOST [FOLDER]      HOST as in the results: nuc; FOLDER: its own clone, kept between runs
set -euo pipefail
host=$1
dir=${2:-${XDG_CACHE_HOME:-$HOME/.cache}/ovdj-latency}
url=${OVDJ_REPO:-https://github.com/fa1k3n/ovdj.git}
branch=latency-results
file=bench/latency/results.csv

[ -d "$dir/.git" ] || git clone -q "$url" "$dir"
cd "$dir"
git fetch -q --prune origin
git checkout -q -f --detach origin/main
git checkout -q -B "$branch" "$(git rev-parse -q --verify "origin/$branch" || git rev-parse origin/main)"
git merge -q --no-edit origin/main # the rows of both are kept (.gitattributes)

commit=$(git rev-parse --short=7 origin/main)
last=$(awk -F, -v h="$host" '$3 == h && $4 == "monitor" { c = $2 } END { print c }' "$file" 2>/dev/null || true)
if [ -n "$last" ] && git diff --quiet "${last%+}" origin/main -- ovcp link stretch spotify Cargo.lock clients/qt/src clients/qt/qml; then
    echo "Nothing new since $last that can change the latency"
    exit 0
fi
busy() { awk '{ exit !($1 > 1.5) }' /proc/loadavg; }
if busy; then echo "The computer is busy: not now"; exit 0; fi
${OVDJ_BUILD:-bench/latency/build.sh}
for _ in $(seq 20); do busy || break; sleep 30; done
if busy; then echo "The computer is busy: not now"; exit 0; fi
said=$(bench/latency/measure.py --host "$host" --commit "$commit" 2>&1 | tr '\r' '\n' | grep -vE '^[^ ].*: [0-9]+/[0-9]+ *$')
echo "$said"
git add "$file"
git commit -q -m "Latency of $commit on $host"
git push -q origin "$branch"
body=$(printf 'Rows for `%s`; nothing else is changed. The last run said:\n\n```\n%s\n```\n' "$file" "$said")
if [ "$(gh pr list --head "$branch" --state open --json number --jq length)" = 0 ]; then
    gh pr create --base main --head "$branch" --title "Latency measurements" --body "$body"
else
    gh pr comment "$branch" --body "$body"
fi
