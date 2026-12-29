#!/bin/bash
# The kit's image, started, with its own firewall and engine (#653): does a computer on the venue's network reach the web screen and OVCP,
# by the cable and by Wi-Fi, and nothing else? The cable and the Wi-Fi are each a pair of virtual cards, and the computer is a network namespace.
#   packaging/kit/image/test-network.sh IMAGE   (as root)
set -euo pipefail
if [ "${1:-}" != inside ]; then
    c=$(podman run -d --privileged --systemd=always -v "$(realpath "$0"):/test-network.sh:ro,Z" "$1" /sbin/init)
    trap 'podman rm -f -t 0 "$c" >/dev/null' EXIT
    podman exec "$c" bash /test-network.sh inside
    exit
fi
[ -e /run/.containerenv ] || { echo "only in a container" >&2; exit 1; }

for _ in {1..60}; do if [ "$(systemctl is-active firewalld 2>/dev/null)" = active ]; then break; fi; sleep 1; done
# the first start waits for a Wi-Fi that is not here
systemctl stop ovdj-kit-first-start.service 2>/dev/null || true
mkdir -p /tmp/bin
printf '#!/bin/sh\ncase "$*" in *"-f TYPE device") echo wifi ;; esac\n' >/tmp/bin/nmcli
printf '#!/bin/sh\n' | tee /tmp/bin/iw >/tmp/bin/hostnamectl
chmod +x /tmp/bin/*
PATH=/tmp/bin:$PATH ovdj-kit setup --country SE >/tmp/out 2>&1 || { cat /tmp/out >&2; journalctl -b --no-pager -o cat | tail -40 >&2; exit 1; }

ip netns add there
there() { nsenter --net=/run/netns/there "$@"; }
# NAME ADDRESS: a card of the kit's, and its other end on that computer
card() {
    ip link add "$1" type veth peer name "$1-far"
    ip link set "$1-far" netns there
    ip addr add "$2.1/24" dev "$1"; ip link set "$1" up
    there ip addr add "$2.2/24" dev "$1-far"; there ip link set "$1-far" up
}
card cable 192.168.91
card wifi 192.168.92
# as NetworkManager does it, for a connection with that zone; the cable's has none
firewall-cmd -q --zone="$(sed -n 's/^zone=//p' /etc/NetworkManager/system-connections/ovdj-own.nmconnection)" --change-interface=wifi

opens() { there timeout 5 bash -c "exec 3<>/dev/tcp/$1/$2" 2>/dev/null; }
wrong=0
for to in 192.168.91.1:cable 192.168.92.1:Wi-Fi; do
    for port in 80 5270; do
        if opens "${to%:*}" $port; then echo "ok port $port by ${to#*:}"; else echo "FAILED: port $port is shut by ${to#*:}" >&2; wrong=1; fi
    done
done
# nobody but the kit's own network asks it for names, and nothing else that listens is let in
python3 -c 'import http.server; http.server.test(port=8099, bind="0.0.0.0")' >/dev/null 2>&1 &
sleep 1
for a in 192.168.91.1 192.168.92.1; do if opens $a 8099; then echo "FAILED: any port is open at $a" >&2; wrong=1; fi; done
if firewall-cmd --zone="$(firewall-cmd --get-default-zone)" --list-services | grep -qwE 'dhcp|dns'; then echo "FAILED: it gives out addresses by the cable" >&2; wrong=1; fi
[ $wrong = 0 ] || firewall-cmd --get-active-zones >&2
exit $wrong
