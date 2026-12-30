#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail

SOURCE_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
readonly SOURCE_DIR
readonly OUTPUT_DIR="/virtual-pi"
readonly IMAGE="$OUTPUT_DIR/sdcard.img.new"
readonly SYSTEM="/mnt/system"
readonly SECTOR_SIZE=512
readonly BOOT_PARTITION_START=16384
readonly SYSTEM_PARTITION_START=1064960

function main {
  mount_image
  install_generic_kernel
  support_virtual_display
  skip_network_wait
  write_first_boot_settings
  umount --recursive "$SYSTEM"
}

function mount_image {
  mkdir -p "$SYSTEM"
  mount -o "loop,offset=$(( SYSTEM_PARTITION_START * SECTOR_SIZE ))" "$IMAGE" "$SYSTEM"
  mount -o "loop,offset=$(( BOOT_PARTITION_START * SECTOR_SIZE )),sizelimit=$(( (SYSTEM_PARTITION_START - BOOT_PARTITION_START) * SECTOR_SIZE ))" \
    "$IMAGE" "$SYSTEM/boot/firmware"
  mount --bind /dev "$SYSTEM/dev"
  mount -t proc proc "$SYSTEM/proc"
  mount -t sysfs sysfs "$SYSTEM/sys"
  mount --bind /etc/resolv.conf "$SYSTEM/etc/resolv.conf"
}

function install_generic_kernel {
  echo "MODULES=most" > "$SYSTEM/etc/initramfs-tools/conf.d/virtual-pi"
  chroot "$SYSTEM" apt-get update --quiet
  DEBIAN_FRONTEND=noninteractive chroot "$SYSTEM" \
    apt-get install --quiet --yes --no-install-recommends linux-image-arm64
  chroot "$SYSTEM" apt-get clean
  cp "$SYSTEM"/boot/vmlinuz-*-arm64 "$OUTPUT_DIR/vmlinuz"
  cp "$SYSTEM"/boot/initrd.img-*-arm64 "$OUTPUT_DIR/initrd.img"
}

function support_virtual_display {
  local -r adapter="/usr/local/lib/opaque-framebuffers.so"
  chroot "$SYSTEM" gcc -shared -fPIC -Wall -Werror -x c -o "$adapter" - < "$SOURCE_DIR/opaque-framebuffers.c"
  mkdir -p "$SYSTEM/etc/systemd/system/psx-launcher.service.d"
  cat > "$SYSTEM/etc/systemd/system/psx-launcher.service.d/virtual-pi.conf" <<SETTINGS
[Service]
Environment=LD_PRELOAD=$adapter
SETTINGS
}

function skip_network_wait {
  chroot "$SYSTEM" systemctl mask systemd-networkd-wait-online.service
}

function write_first_boot_settings {
  cat > "$SYSTEM/boot/firmware/user-data" <<SETTINGS
#cloud-config
hostname: virtual-pi
manage_etc_hosts: true
users:
  - default
  - name: $PI_USER
    ssh_authorized_keys:
      - $( cat "$OUTPUT_DIR/ssh-key.pub" )
SETTINGS
  cat > "$SYSTEM/boot/firmware/network-config" <<SETTINGS
network:
  version: 2
  ethernets:
    wired:
      match:
        name: "e*"
      dhcp4: true
SETTINGS
}

main "$@"
