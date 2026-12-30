#!/bin/bash
# The kit's own Wi-Fi (#668), with NetworkManager, wpa_supplicant and radios that Linux makes up (mac80211_hwsim): can a phone that knows only
# WPA2 join it, and one that takes only WPA3? And is Bluetooth off? A container has no radios of its own, so the image starts as a virtual
# computer: by hand, on an x86_64 computer with KVM, qemu and e2fsprogs, and not in the nightly build. As yourself, with podman.
#   packaging/kit/image/test-wifi.sh IMAGE
set -euo pipefail
if [ "${1:-}" != inside ]; then
    T=$(mktemp -d "${TMPDIR:-/var/tmp}/ovdj-wifi.XXXXXX")
    trap 'podman rmi -f "localhost/ovdj-wifi-$$" >/dev/null 2>&1 || true; rm -rf "$T"' EXIT
    mkdir "$T/share"; cp "$0" "$T/share/test"
    podman build -q -t "localhost/ovdj-wifi-$$" --build-arg "IMAGE=$1" -f - "$T/share" >/dev/null 2>&1 <<'C'
ARG IMAGE
FROM ${IMAGE}
RUN dnf -y -q --setopt=install_weak_deps=False install "kernel-modules-internal-$(ls /usr/lib/modules)" && depmod "$(ls /usr/lib/modules)"
RUN printf '[Mount]\nWhat=t\nWhere=/run/t\nType=9p\nOptions=trans=virtio,version=9p2000.L\n' >/etc/systemd/system/run-t.mount \
 && printf '[Unit]\nAfter=multi-user.target run-t.mount\nRequires=run-t.mount\n[Service]\nType=oneshot\nStandardOutput=file:/dev/hvc0\nStandardError=file:/dev/hvc0\nExecStart=/bin/bash /run/t/test inside\nExecStopPost=/usr/bin/systemctl --no-block poweroff\n' >/etc/systemd/system/t.service \
 && mkdir -p /etc/systemd/system/graphical.target.wants && ln -s ../t.service /etc/systemd/system/graphical.target.wants/ \
 && systemctl mask ovdj-kit-first-start.service ovdj-kit-grow.service greenboot-healthcheck.service serial-getty@hvc0.service
C
    podman run --rm "localhost/ovdj-wifi-$$" sh -c 'cat /usr/lib/modules/*/vmlinuz' >"$T/vmlinuz"
    truncate -s 6G "$T/root"
    # shellcheck disable=SC2016
    podman unshare sh -c 'at=$(podman image mount "$1") && mke2fs -q -t ext4 -d "$at" "$2"; podman image unmount "$1" >/dev/null' - "localhost/ovdj-wifi-$$" "$T/root"
    timeout 400 qemu-system-x86_64 -enable-kvm -cpu host -m 2500 -smp 3 -nographic -nic none -kernel "$T/vmlinuz" \
        -append "root=/dev/vda rw selinux=0 console=ttyS0 quiet" -drive "file=$T/root,if=virtio,format=raw" \
        -virtfs "local,path=$T/share,mount_tag=t,security_model=none,readonly=on" \
        -device virtio-serial -chardev "file,id=o,path=$T/says" -device virtconsole,chardev=o </dev/null >"$T/console" 2>&1 || true
    cat "$T/says" || true
    grep -q '^All right' "$T/says" && exit
    tail -20 "$T/console" >&2; exit 1
fi

wrong=0
ok() { echo "ok $*"; }
bad() { echo "FAILED: $*"; wrong=1; }
C=/etc/NetworkManager/system-connections/ovdj-own.nmconnection
modprobe mac80211_hwsim radios=2
for _ in {1..30}; do if nmcli -t -f DEVICE device | grep -x wlan1 >/dev/null; then break; fi; sleep 1; done
nmcli device set wlan1 managed no
ovdj-kit setup --country SE >/tmp/out 2>&1 || { cat /tmp/out; journalctl -b -u NetworkManager --no-pager -o cat | tail -30; exit 1; }
psk=$(sed -n 's/^psk=//p' $C)

# joins as a phone that knows KEYS, with 802.11w PMF (0: not at all, 1: can, 2: must): the key it got, or nothing
phone() {
    local s='' _
    ip link set wlan1 up
    printf 'ctrl_interface=/run/phone\nnetwork={\nssid="OV DJ"\nkey_mgmt=%s\npsk="%s"\nieee80211w=%s\n}\n' "$1" "${3:-$psk}" "$2" >/tmp/phone.conf
    wpa_supplicant -B -i wlan1 -c /tmp/phone.conf -f /tmp/phone.log >/dev/null
    for _ in {1..30}; do
        s=$(wpa_cli -p /run/phone -i wlan1 status 2>/dev/null || true)
        if [[ $s == *wpa_state=COMPLETED* ]]; then break; fi
        sleep 0.5
    done
    [[ $s != *wpa_state=COMPLETED* ]] || sed -n 's/^key_mgmt=//p' <<<"$s"
    wpa_cli -p /run/phone -i wlan1 terminate >/dev/null; sleep 1
}
is() { local got; got=$(phone "$2" "$3" "${5:-}"); if [ "$got" = "$4" ]; then ok "$1: ${got:-does not join}"; else bad "$1: \"$got\", not \"$4\""; fi; }
is "an old phone, WPA2" WPA-PSK 0 WPA2-PSK
is "a phone that takes only WPA3" SAE 2 SAE
is "a phone that takes both has WPA3" "WPA-PSK SAE" 1 SAE
is "a wrong password, WPA2" WPA-PSK 0 "" wrong-wrong
is "a wrong password, WPA3" SAE 2 "" wrong-wrong

for p in password 12345678 hejhej123; do
    said=$(printf 'own\nRink\n%s\n' "$p" | ovdj-kit answer 2>/dev/null) || true
    if [ "$said" = "no common" ]; then ok "refused as too common: $p"; else bad "taken: $p"; fi
done
[ "$(sed -n 's/^psk=//p' $C)" = "$psk" ] || bad "the password changed"
if modprobe bluetooth 2>/dev/null || [ -e /sys/module/bluetooth ]; then bad "Bluetooth is there"; else ok "no Bluetooth"; fi
[ $wrong = 0 ] || exit 1
echo "All right"
