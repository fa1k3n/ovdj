#!/bin/bash
# Runs shellcheck on every shell script here, whatever it is called (#851): what has a first line for a shell, or ends in .sh.
# From the level "warning"; its notes are matters of taste. On Fedora: dnf install ShellCheck
#   packaging/shellcheck.sh
set -euo pipefail
cd "$(dirname "$0")/.."
scripts=()
while IFS= read -r -d '' f; do
    [ -f "$f" ] || continue
    case $f in *.sh) scripts+=("$f"); continue ;; esac
    first=; IFS= read -r first <"$f" 2>/dev/null || true
    if [[ $first =~ ^#!.*[/\ ](ba|da)?sh([[:space:]]|$) ]]; then scripts+=("$f"); fi
done < <(git ls-files -z -- ':!*.png' ':!*.wav' ':!*.woff2')
shellcheck --severity=warning "${scripts[@]}"
echo "ok ${#scripts[@]} shell scripts"
