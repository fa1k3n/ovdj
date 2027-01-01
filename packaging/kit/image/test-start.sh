#!/bin/bash
# The music does not wait for a network when a kit starts (#833), asked of systemd in the image itself: everything that has to be there before the
# user that plays, and what that waits for in its turn. And the small first system is in the image, with what it needs.
#   packaging/kit/image/test-start.sh IMAGE
set -euo pipefail
image=$1
id=$(podman run -d --rm --systemd=always --network=none --label ovdj-test=start "$image" /sbin/init)
trap 'podman rm -f "$id" >/dev/null' EXIT
podman exec -i "$id" bash -s <<'IN'
set -euo pipefail
wrong=0
fail() { echo "FAILED: $*" >&2; wrong=1; }
for i in $(seq 60); do systemctl list-units >/dev/null 2>&1 && break; sleep 1; done
# what a unit comes after, through all of them. A mere order counts too: whatever of it is started at all is waited for
before() {
    python3 - "$@" <<'P'
import subprocess, sys
seen, todo = {}, [(u, None) for u in sys.argv[1:]]
while todo:
    for u, by in todo: seen.setdefault(u, by)
    names = [u for u, _ in todo]
    said = subprocess.run(["systemctl", "show", "-p", "Id", "-p", "After", "--", *names], capture_output=True, text=True, check=True).stdout
    todo = []
    for part in said.strip().split("\n\n"):
        v = dict(l.split("=", 1) for l in part.splitlines())
        todo += [(a, v["Id"]) for a in v["After"].split() if a not in seen]
for u in seen:
    way, at = [u], seen[u]
    while at: way.append(at); at = seen[at]
    print(u, " <- ".join(way))
P
}
all=$(before user@1000.service systemd-user-sessions.service systemd-logind.service)
grep -q '^ovdj-kit-start.service ' <<<"$all" || fail "the sound's own part is not before the user: the card may come back too loud"
for u in NetworkManager.service NetworkManager-wait-online.service firewalld.service wpa_supplicant.service network.target network-online.target greenboot-healthcheck.service bootloader-update.service ovdj-kit-start-network.service; do
    if way=$(grep "^$u " <<<"$all"); then fail "the music waits for ${way#* }"; fi
done
[ $wrong = 1 ] || echo "ok the music waits for no network, of $(wc -l <<<"$all") that come before it"
if way=$(before greenboot-healthcheck.service | grep '^network-online.target '); then fail "greenboot waits for ${way#* }"; else echo "ok nor does greenboot wait for the internet"; fi
# Engine may listen before the firewall is up, but no network is: so nobody reaches it before the firewall says who may
if before NetworkManager.service | grep -q '^firewalld.service '; then echo "ok the firewall is up before any network"; else fail "a network may come before the firewall"; fi

cd /usr/lib/modules/*
parts=$(lsinitrd -m initramfs.img)
for p in ostree bootc kernel-modules; do grep -qx $p <<<"$parts" || fail "no $p in the first system"; done
for p in network-manager ignition lvm crypt; do ! grep -qx $p <<<"$parts" || fail "$p is in the first system"; done
groups=$(lsinitrd -f etc/nsswitch.conf initramfs.img; lsinitrd -f etc/authselect/nsswitch.conf initramfs.img)
grep -q '^group:.*altfiles' <<<"$groups" || fail "the first system does not know the groups of the devices"
echo "ok the first system is $(($(stat -c %s initramfs.img) / 1000000)) MB"
grep -q '"quiet"' /usr/lib/bootc/kargs.d/10-ovdj-kit.toml || fail "every line of the start goes to the serial line"
exit $wrong
IN
