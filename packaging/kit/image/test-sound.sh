#!/bin/bash
# The kit's image: once it is set up, may its user open the sound card (#652)? The image's own users, groups and engine, in a container;
# only what needs a running system is a stand-in.
#   packaging/kit/image/test-sound.sh IMAGE
set -euo pipefail
if [ "${1:-}" != inside ]; then
    exec podman run --rm -v "$(realpath "$0"):/test-sound.sh:ro,Z" "$1" bash /test-sound.sh inside
fi
# never on a computer of somebody's: this changes its users
[ -e /run/.containerenv ] || { echo "only in a container" >&2; exit 1; }

mkdir -p /tmp/bin /dev/snd
for c in iw systemctl firewall-cmd loginctl hostnamectl sysctl; do printf '#!/bin/sh\n' >/tmp/bin/$c; done
printf '#!/bin/sh\ncase "$*" in *"-f TYPE device") echo wifi ;; esac\n' >/tmp/bin/nmcli
# the user's own service manager: here it only starts the engine
cat >/tmp/bin/as-ovdj <<'EOF'
#!/bin/sh
exec setpriv --reuid ovdj --regid ovdj --init-groups env HOME=/home/ovdj "$@"
EOF
cat >/tmp/bin/runuser <<'EOF'
#!/bin/sh
case "$*" in *" restart ovdj-engine.service")
    as-ovdj ovdj-engine --config /home/ovdj/.config/ovdj/default.toml --media /home/ovdj/Music --data /tmp/data --ws 127.0.0.1:5993 >/tmp/engine 2>&1 & ;;
esac
EOF
chmod +x /tmp/bin/*
mkdir -m 777 /tmp/data
export PATH=/tmp/bin:$PATH
# as udev makes them
card=/dev/snd/pcmC0D0p
touch $card; chgrp audio $card; chmod 660 $card

may() {
    as-ovdj test -w $card || { echo "FAILED: $1: the user ovdj may not open the sound card: $(id ovdj)" >&2; exit 1; }
    as-ovdj test -r /home/ovdj/.config/pulse/cookie || { echo "FAILED: $1: PipeWire does not let the user ovdj in" >&2; exit 1; }
    echo "ok $1: $(id -nG ovdj)"
}
ovdj-kit setup --country SE >/tmp/out 2>&1 || { cat /tmp/out /tmp/engine >&2; exit 1; }
may "a new kit"
# as a version before #645 left it
sed -i '/^audio:/d' /etc/group; rm -r /home/ovdj/.config/pulse
if as-ovdj test -w $card; then echo "FAILED: this test tells nothing" >&2; exit 1; fi
ovdj-kit start
may "a kit from an older version, at its next start"
