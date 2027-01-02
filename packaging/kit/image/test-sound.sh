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
*-u\ ovdj\ --\ env\ *) ;;
*) shift 3; exec as-ovdj "$@" ;;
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

# a program that got in as that user has left links in its folder: root writes nowhere by them (#891)
cp -a /etc /tmp/etc.was
rm -r /home/ovdj/.config/pulse; as-ovdj mkdir /home/ovdj/.config/pulse
as-ovdj ln -s /etc/systemd/system/ovdj-update-install.service /home/ovdj/.config/pulse/cookie
ovdj-kit start >/tmp/out
mv /home/ovdj/.config /home/ovdj/was; as-ovdj ln -s /etc /home/ovdj/.config
ovdj-kit start >>/tmp/out
mkdir -p /run/ovdj-usb; as-ovdj ln -s /etc/systemd /home/ovdj/Music/USB
printf '#!/bin/sh\ncase "$*" in *export*) printf "TYPE=exfat\\nLABEL=system\\n" ;; *) echo system ;; esac\n' >/tmp/bin/blkid
printf '#!/bin/sh\n' >/tmp/bin/lsblk; cp /tmp/bin/lsblk /tmp/bin/mount; chmod +x /tmp/bin/*
if /usr/libexec/ovdj/ovdj-usb add sda1 >>/tmp/out; then echo "FAILED: a stick is laid where a link leads" >&2; exit 1; fi
now() { (cd "$1" && find . -printf '%p %u %g %m %l\n' | grep -v '^\./group-\? ' | sort); }
diff <(now /tmp/etc.was) <(now /etc) >&2 || { echo "FAILED: root wrote in /etc" >&2; exit 1; }
rm /home/ovdj/.config /home/ovdj/Music/USB; mv /home/ovdj/was /home/ovdj/.config; rm /home/ovdj/.config/pulse/cookie
# pipes in place of its files: nothing waits for somebody to write in them
mkdir -p /home/ovdj/.config/wireplumber/wireplumber.conf.d
for f in pulse/cookie wireplumber/wireplumber.conf.d/60-ovdj-kit.conf ovdj/default.toml; do
    [ ! -e /home/ovdj/.config/$f ] || mv /home/ovdj/.config/$f /tmp/"${f##*/}"
    as-ovdj mkfifo /home/ovdj/.config/$f
done
rm /etc/ovdj-kit/headphones-once
timeout 60 ovdj-kit start >>/tmp/out || { echo "FAILED: the start waits for a pipe" >&2; exit 1; }
may "after pipes in the place of its files"
rm /home/ovdj/.config/wireplumber/wireplumber.conf.d/60-ovdj-kit.conf /home/ovdj/.config/ovdj/default.toml
for f in wireplumber/wireplumber.conf.d/60-ovdj-kit.conf ovdj/default.toml; do [ ! -e /tmp/"${f##*/}" ] || cp -p /tmp/"${f##*/}" /home/ovdj/.config/$f; done
# and a folder of root's, which an older version left, is no hindrance
mkdir /home/ovdj/Music/USB
/usr/libexec/ovdj/ovdj-usb add sda1 >>/tmp/out
[ "$(stat -c %U /home/ovdj/Music/USB/system)" = ovdj ] || { echo "FAILED: no folder for the stick" >&2; exit 1; }
ovdj-kit start
may "after links that led elsewhere"
