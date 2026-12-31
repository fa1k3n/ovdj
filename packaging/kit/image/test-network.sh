#!/bin/bash
# The kit's image, started, with its own firewall and engine (#653): does a computer on the venue's network reach the web screen and OVCP,
# by the cable and by Wi-Fi, and nothing else? Is all encrypted on the venue's (#664)? And does anything pass between the two (#669)? The cable and the Wi-Fi are each a pair of virtual
# cards, with a computer at the far end that is a network namespace. The kit's own network is NetworkManager's, from the kit's own file.
#   packaging/kit/image/test-network.sh IMAGE   (as root)
set -euo pipefail
if [ "${1:-}" != inside ]; then
    c=$(podman run -d --privileged --systemd=always -v "$(realpath "$0"):/test-network.sh:ro,Z" "$1" /sbin/init)
    trap 'podman rm -f -t 0 "$c" >/dev/null' EXIT
    podman exec "$c" bash /test-network.sh inside
    exit
fi
[ -e /run/.containerenv ] || { echo "only in a container" >&2; exit 1; }

for _ in {1..90}; do if [ "$(systemctl is-active firewalld 2>/dev/null)" = active ] && nmcli general >/dev/null 2>&1; then break; fi; sleep 1; done
# the first start waits for a Wi-Fi that is not here
systemctl stop ovdj-kit-first-start.service 2>/dev/null || true
mkdir -p /tmp/bin
printf '#!/bin/sh\ncase "$*" in *"-f TYPE device") echo wifi ;; esac\n' >/tmp/bin/nmcli
printf '#!/bin/sh\n' | tee /tmp/bin/iw >/tmp/bin/hostnamectl
chmod +x /tmp/bin/*
PATH=/tmp/bin:$PATH ovdj-kit setup --country SE >/tmp/out 2>&1 || { cat /tmp/out >&2; journalctl -b --no-pager -o cat | tail -40 >&2; exit 1; }

at() { nsenter --net="/run/netns/$1" "${@:2}"; }   # on the computer that is there: phone or venue
# NAME PLACE ADDRESS: a card of the kit's, and its other end on that computer
card() {
    ip netns add "$2"
    ip link add "$1" type veth peer name "$1-far"
    ip link set "$1-far" netns "$2"
    nmcli device set "$1" managed yes
    at "$2" ip link set lo up; at "$2" ip addr add "$3/24" dev "$1-far"; at "$2" ip link set "$1-far" up
}
card cable venue 192.168.91.2
card wifi phone 10.42.0.77
# the kit's own network, but for the radio
C=/etc/NetworkManager/system-connections
sed -e '/^\[wifi/,/^$/d' -e 's/^id=.*/id=wifi/; s/^type=wifi/type=ethernet\ninterface-name=wifi/' $C/ovdj-own.nmconnection >$C/test.nmconnection
chmod 600 $C/test.nmconnection
nmcli connection load $C/test.nmconnection
nmcli connection add type ethernet ifname cable con-name cable ipv4.method manual ipv4.addresses 192.168.91.1/24 ipv4.gateway 192.168.91.2 ipv4.dns 192.168.91.2 ipv4.ignore-auto-dns yes ipv6.method disabled >/dev/null
# the kit asks the venue's name server, as it would by a cable (the container has another; the file is a mount, so it is written in place)
echo nameserver 192.168.91.2 >/etc/resolv.conf
for n in wifi cable; do nmcli --wait 30 connection up $n >/dev/null; done
# both know the way through the kit
at phone ip route add default via 10.42.0.1
at venue ip route add 10.42.0.0/24 via 192.168.91.1

# FROM ADDRESS PORT
opens() { at "$1" timeout 5 bash -c "exec 3<>/dev/tcp/$2/$3" 2>/dev/null; }
wrong=0
for port in 80 443 5273; do
    if opens venue 192.168.91.1 $port; then echo "ok port $port by cable"; else echo "FAILED: port $port is shut by cable" >&2; wrong=1; fi
done
for port in 80 443 5270 5273; do
    if opens phone 10.42.0.1 $port; then echo "ok port $port by Wi-Fi"; else echo "FAILED: port $port is shut by Wi-Fi" >&2; wrong=1; fi
done

# On the venue's network all is encrypted (#664): plain OVCP is shut, and the plain page only leads to the other. Whoever is there knows the way to
# the kit's own address too, and gets no further by it.
for to in 192.168.91.1 10.42.0.1; do
    if opens venue $to 5270; then echo "FAILED: plain OVCP is open by cable, at $to" >&2; wrong=1; else echo "ok no plain OVCP by cable, at $to"; fi
    said=$(at venue curl -s -m 5 -D - "http://$to/" || true)
    if grep -qi '^x-ovdj-only-encrypted' <<<"$said" && ! grep -q app.js <<<"$said"; then echo "ok the plain page by cable, at $to, only leads to the other"
    else echo "FAILED: the plain page by cable, at $to: ${said:0:200}" >&2; wrong=1; fi
done
if at phone curl -s -m 5 http://10.42.0.1/ | grep -q app.js; then echo "ok the page by Wi-Fi, as before"; else echo "FAILED: no page by Wi-Fi" >&2; wrong=1; fi
if ! at venue curl -sk -m 5 https://192.168.91.1/ | grep -q app.js; then echo "FAILED: no encrypted page by cable" >&2; wrong=1; fi
# A device pairs there, and sends an update, while somebody on the network records all of it; and once on the kit's own Wi-Fi, where the record has it
cat >/tmp/pairs.py <<'P'
import json, socket, ssl, subprocess, sys, threading, time
card, host, encrypted = sys.argv[1], sys.argv[2], sys.argv[3] == "yes"
pin = sys.stdin.readline().strip()
record, over = [], threading.Event()
def listen():
    s = socket.socket(socket.AF_PACKET, socket.SOCK_RAW, socket.ntohs(3)); s.bind((card, 0)); s.settimeout(0.2)
    while not over.is_set():
        try: record.append(s.recv(65535))
        except OSError: pass
t = threading.Thread(target=listen); t.start(); time.sleep(0.5)
def way(plain, tls):
    s = socket.create_connection((host, tls if encrypted else plain), 5)
    if not encrypted: return s
    c = ssl.create_default_context(); c.check_hostname = False; c.verify_mode = ssl.CERT_NONE
    return c.wrap_socket(s, server_hostname="ovdj.local")
s = way(5270, 5273); f = s.makefile("rwb")
f.write(b"PAIR %s \"Desk\"\r\n" % pin.encode()); f.flush()
said = f.readline(); assert b"201 PAIR OK" in said, said
token = json.loads(f.readline())["token"]
s = way(80, 443); body = b"THE-UPDATE-FILE" * 50
s.sendall(b"POST /update HTTP/1.1\r\nHost: ovdj.local\r\nAuthorization: Bearer %s\r\nContent-Length: %d\r\n\r\n%s" % (token.encode(), len(body), body))
answer = s.recv(9999); assert b"not paired" not in answer, answer
time.sleep(0.5); over.set(); t.join()
all = b"".join(record); assert len(all) > 2000, "nothing was recorded"
print(*[w for w, x in (("PIN", pin.encode()), ("token", token.encode()), ("update", b"THE-UPDATE-FILE")) if x in all])
P
pairs() { ovdj-kit pin | sed -n 's/^PIN: \([0-9]*\).*/\1/p' | at "$1" python3 /tmp/pairs.py "$2" "$3" "$4"; }
if read=$(pairs venue cable-far 192.168.91.1 yes) && [ -z "$read" ]; then echo "ok whoever records the venue's network reads no PIN, token or update"; else echo "FAILED: by cable they read: $read" >&2; wrong=1; fi
[ "$(pairs phone wifi-far 10.42.0.1 no)" = "PIN token update" ] || { echo "FAILED: the record of the kit's own Wi-Fi does not have them, so this shows nothing" >&2; wrong=1; }
# nobody but the kit's own network asks it for names, and nothing else that listens is let in
python3 -c 'import http.server; http.server.test(port=8099, bind="0.0.0.0")' >/dev/null 2>&1 &
sleep 1
if opens venue 192.168.91.1 8099; then echo "FAILED: any port is open by cable" >&2; wrong=1; fi
if opens phone 10.42.0.1 8099; then echo "FAILED: any port is open by Wi-Fi" >&2; wrong=1; fi
if firewall-cmd --zone="$(firewall-cmd --get-default-zone)" --list-services | grep -qwE 'dhcp|dns'; then echo "FAILED: it gives out addresses by the cable" >&2; wrong=1; fi
[ $wrong = 0 ] || firewall-cmd --get-active-zones >&2

# Nothing passes between the two (#669): to a computer on the other side, by TCP and by ping, or by a question for a name.
at phone python3 -c 'import http.server; http.server.test(port=8098, bind="0.0.0.0")' >/dev/null 2>&1 &
at venue python3 -c 'import http.server; http.server.test(port=8098, bind="0.0.0.0")' >/dev/null 2>&1 &
at venue python3 - >/tmp/names 2>&1 <<'P' &
import socket
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.bind(("192.168.91.2", 53))
while True:
    print(b"venue-only" in s.recvfrom(999)[0], flush=True)
P
sleep 1
name() {   # a phone asks the kit for a name that only the venue's network could know
    at phone python3 -c 'import socket
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM); s.settimeout(2)
s.sendto(b"\x12\x34\1\0\0\1\0\0\0\0\0\0\x0avenue-only\4test\0\0\1\0\1", ("10.42.0.1", 53))
try: s.recv(999)
except OSError: pass'
}
# What passes, a word for each
passes() {
    if opens phone 192.168.91.2 8098; then echo "Wi-Fi to cable, TCP;"; fi
    if opens venue 10.42.0.77 8098; then echo "cable to Wi-Fi, TCP;"; fi
    if at phone ping -c 1 -W 2 192.168.91.2 >/dev/null 2>&1; then echo "Wi-Fi to cable, ping;"; fi
    if at venue ping -c 1 -W 2 10.42.0.77 >/dev/null 2>&1; then echo "cable to Wi-Fi, ping;"; fi
    : >/tmp/names; name; if grep -q True /tmp/names; then echo "a question for a name;"; fi
}
shut() {
    local all
    all=$(passes)
    if [ -z "$all" ]; then echo "ok nothing passes $1"; else echo "FAILED: passes $1: "$all >&2; wrong=1; fi
}
[ "$(sysctl -n net.ipv4.conf.wifi.forwarding)" = 1 ] || { echo "FAILED: NetworkManager does not share it here, so this shows nothing" >&2; wrong=1; }
lock() { systemctl restart ovdj-kit-closed.service 2>/dev/null || true; }
unlock() { nft delete table inet ovdj-kit 2>/dev/null || true; }
shut "with the firewall"
unlock
shut "with the firewall alone"
lock
systemctl stop firewalld
shut "with the firewall stopped"
# and this test would see it
unlock
[[ $(passes) == *"Wi-Fi to cable, TCP"* ]] || { echo "FAILED: with both open nothing passes either, so this shows nothing" >&2; wrong=1; }
lock
systemctl start firewalld
firewall-cmd -q --reload
nft list table inet ovdj-kit >/dev/null 2>&1 || { echo "FAILED: the kit's own rule is not there when the firewall has started again" >&2; wrong=1; }
shut "when the firewall has started again"
exit $wrong
