#!/bin/bash
# The kit's image as a file to flash to an SD card (#147), for a Raspberry Pi 4 and any other computer that starts by UEFI.
#   sudo packaging/kit/image/make-card.sh IMAGE OUT.raw [SIZE]
# IMAGE is in root's podman, and of this computer's processor: bootc runs in it. SIZE is 8G if not given; the kit grows to the card.
set -euo pipefail
image=$1 out=$(realpath -m "$2") size=${3:-8G}
here=$(cd "$(dirname "$0")" && pwd)
fedora=${FEDORA:-quay.io/fedora/fedora:45}
work=$(mktemp -d)
loop=
trap 'umount "$work/card" 2>/dev/null || true; [ -z "$loop" ] || losetup -d "$loop"; rm -rf "$work"' EXIT

rm -f "$out"; truncate -s "$size" "$out"
# --generic-image: a loader for any computer, and nothing said to the firmware of this one
podman run --rm --privileged --pid=host --security-opt label=type:unconfined_t -v /dev:/dev -v /var/lib/containers:/var/lib/containers \
    -v "$(dirname "$out"):/out" "$image" bootc install to-disk --generic-image --via-loopback --wipe --filesystem ext4 --skip-fetch-check "/out/$(basename "$out")"

# What a Raspberry Pi reads before anything else: its firmware, and U-Boot, which gives it UEFI. bootc does not know of them.
mkdir "$work/fw" "$work/card"
podman run --rm --security-opt label=disable -v "$work/fw:/fw" "$fedora" bash -euc '
    cd /tmp; dnf -q -y install cpio
    dnf -q -y --forcearch=aarch64 --repo=fedora,updates download bcm2711-firmware bcm2835-firmware bcm283x-firmware bcm283x-overlays uboot-images-armv8
    { echo "What starts the computer, from Fedora: the package, its licence and its source (#991)"; rpm -qp --qf "%{NAME} %{VERSION}-%{RELEASE}: %{LICENSE}: %{SOURCERPM}\n" /tmp/*.rpm 2>/dev/null; } >/fw/ovdj-firmware.txt
    cd /fw; for r in /tmp/*.rpm; do rpm2cpio "$r" | cpio -idm --quiet; done'
loop=$(losetup -fP --show "$out")
udevadm settle
esp=$(lsblk -rno PATH,PARTTYPE "$loop" | awk '$2 == "c12a7328-f81f-11d2-ba4b-00a0c93ec93b" { print $1 }')
# GRUB's menu is not waited for (#833): it comes when Esc or F4 is held
root=$(lsblk -rnbo SIZE,PATH "$loop" | grep "${loop}p" | sort -rn | awk '{ print $2; exit }')
mount "$root" "$work/card"
grub=$work/card/boot/grub2/grub.cfg
sed -i 's/^set timeout_style=menu$/set timeout_style=hidden/; s/^set timeout=1$/set timeout=0/' "$grub"
[ "$(grep -cxE 'set timeout_style=hidden|set timeout=0' "$grub")" = 2 ] || { echo "make-card: GRUB's file is not as it was" >&2; exit 1; }
umount "$work/card"

mount "$esp" "$work/card"
cp -r "$work/fw/boot/efi/." "$work/card/"
cp "$work/fw/usr/share/uboot/rpi_arm64/u-boot.bin" "$work/card/rpi-u-boot.bin"
# U-Boot waits 2 s for a key (#833). One second, and not none: with 0 this U-Boot starts nothing at all, as its menu of what there is to start has the
# same setting. Nor is its look for USB left out, which takes a while too: a kit on a USB disk would not start. Both tried on QEMU's raspi4b and raspi3b
LC_ALL=C sed -i 's/\x00bootdelay=2\x00/\x00bootdelay=1\x00/' "$work/card/rpi-u-boot.bin"
grep -qaP '\x00bootdelay=1\x00' "$work/card/rpi-u-boot.bin" || { echo "make-card: U-Boot is not as it was" >&2; exit 1; }
# the box (#532): the display on SPI, and the Pi's activity lamp on the front
cat >>"$work/card/config.txt" <<'EOF'

# The OV DJ kit's box: the display (SPI, pins 18, 19 and 22 to 24) and the green lamp (GPIO17, pin 11). The button (GPIO3, pin 5)
# needs nothing here: no dtoverlay=gpio-shutdown, which would not ask while music plays
[pi4]
dtparam=spi=on
dtoverlay=act-led,gpio=17
# no Bluetooth: the box has no use for it (#668)
dtoverlay=disable-bt
[all]
# a quicker start (#833): no colours on a screen that nobody has, no wait, and full speed for the first 30 s
disable_splash=1
boot_delay=0
initial_turbo=30
EOF
sed 's/$/\r/' "$here/ovdj-kit.txt" >"$work/card/ovdj-kit.txt"
sed 's/$/\r/' "$work/fw/ovdj-firmware.txt" >"$work/card/ovdj-firmware.txt"
grep -q '^uboot-images-armv8 .*src.rpm' "$work/card/ovdj-firmware.txt" || { echo "make-card: it is not known what starts the computer" >&2; exit 1; }
for f in overlays/act-led.dtbo overlays/disable-bt.dtbo start4.elf fixup4.dat bcm2711-rpi-4-b.dtb config.txt rpi-u-boot.bin EFI/BOOT ovdj-kit.txt; do
    [ -e "$work/card/$f" ] || { echo "make-card: no $f on the card" >&2; exit 1; }
done
umount "$work/card"
cp "$work/fw/ovdj-firmware.txt" "${out%.raw}-firmware.txt"
echo "made $out, and ${out%.raw}-firmware.txt: what starts a Raspberry Pi with it"
