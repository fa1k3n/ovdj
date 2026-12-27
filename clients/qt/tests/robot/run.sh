#!/bin/sh
# Run the Robot tests of the desktop client. Builds a venv with Robot Framework on first use.
# The server and the client must be built: cargo build --release -p ovdj-engine --features server,spotify, and cmake --build clients/qt/build.
# Any arguments go to robot, for example --include DC-09 or --outputdir DIR.
set -e
here=$(cd "$(dirname "$0")" && pwd)
venv="$here/.venv"
if [ ! -x "$venv/bin/robot" ]; then
    python3 -m venv "$venv"
    "$venv/bin/pip" install --quiet -r "$here/requirements.txt"
fi
# ctest builds the venv once, before the suites run at the same time
[ -n "$ROBOT_SETUP_ONLY" ] && exit 0
cd "$here"
# a stuck run ends after ROBOT_LIMIT seconds (an hour), and nothing it started is left (#525)
exec "$venv/bin/python3" "$here/guard.py" "$venv/bin/robot" --listener "$here/guard.py" \
    --outputdir "${ROBOT_OUTPUT:-$here/results}" --loglevel INFO "$@" "${ROBOT_SUITES:-suites}"
