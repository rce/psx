#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"
source "$repo/scripts/lib/virtual-pi.sh"

readonly OS_IMAGE_NAME="2026-12-24-raspios-trixie-arm64-lite.img"
readonly OS_IMAGE_URL="https://downloads.raspberrypi.com/raspios_lite_arm64/images/raspios_lite_arm64-2026-12-24/$OS_IMAGE_NAME.xz"
readonly SD_CARD_SIZE="24G"
readonly BOOT_TIMEOUT_SECONDS=180

function main {
  require_command qemu-system-aarch64
  require_command xz
  require_docker
  require_virtual_pi_stopped

  if [[ ! -f "$VIRTUAL_PI_DIR/sdcard.img" ]]; then
    create_virtual_pi
  fi
  start_in_background
  deploy
  shut_down
  info "Done. Start it with ./scripts/run-virtual-pi.sh"
}

function create_virtual_pi {
  mkdir -p "$VIRTUAL_PI_DIR/bin"
  download_os_image
  create_ssh_access
  info "Preparing the SD card image"
  xz --decompress --stdout "$VIRTUAL_PI_DIR/$OS_IMAGE_NAME.xz" > "$VIRTUAL_PI_DIR/sdcard.img.new"
  docker run --rm --privileged \
    --env PI_USER="$VIRTUAL_PI_USER" \
    --volume "$VIRTUAL_PI_DIR:/virtual-pi" \
    --volume "$repo/pi/virtual:/source:ro" \
    "$VIRTUAL_PI_TOOLS_IMAGE" bash /source/prepare-image.sh
  truncate -s "$SD_CARD_SIZE" "$VIRTUAL_PI_DIR/sdcard.img.new"
  mv "$VIRTUAL_PI_DIR/sdcard.img.new" "$VIRTUAL_PI_DIR/sdcard.img"
}

function download_os_image {
  cd "$VIRTUAL_PI_DIR"
  if [[ ! -f "$OS_IMAGE_NAME.xz" ]]; then
    info "Downloading $OS_IMAGE_NAME"
    curl --fail --silent --show-error --location --output "$OS_IMAGE_NAME.xz.new" "$OS_IMAGE_URL"
    mv "$OS_IMAGE_NAME.xz.new" "$OS_IMAGE_NAME.xz"
  fi
  curl --fail --silent --show-error --location --remote-name "$OS_IMAGE_URL.sha256"
  shasum --algorithm 256 --check "$OS_IMAGE_NAME.xz.sha256" >/dev/null
  cd "$repo"
}

function create_ssh_access {
  if [[ ! -f "$VIRTUAL_PI_DIR/ssh-key" ]]; then
    ssh-keygen -q -t ed25519 -N "" -C virtual-pi -f "$VIRTUAL_PI_DIR/ssh-key"
  fi
  rm -f "$VIRTUAL_PI_DIR/known_hosts"
  cat > "$VIRTUAL_PI_DIR/ssh-config" <<CONFIG
Host virtual-pi
  HostName 127.0.0.1
  Port $VIRTUAL_PI_SSH_PORT
  User $VIRTUAL_PI_USER
  IdentityFile "$VIRTUAL_PI_DIR/ssh-key"
  IdentitiesOnly yes
  StrictHostKeyChecking accept-new
  UserKnownHostsFile "$VIRTUAL_PI_DIR/known_hosts"
  ConnectTimeout 3
  LogLevel ERROR
CONFIG
  cat > "$VIRTUAL_PI_DIR/bin/ssh" <<SSH
#!/bin/sh
exec "$( command -v ssh )" -F "$VIRTUAL_PI_DIR/ssh-config" "\$@"
SSH
  chmod +x "$VIRTUAL_PI_DIR/bin/ssh"
}

function start_in_background {
  info "Starting the virtual Pi"
  ( run_virtual_pi none -display none ) &
  virtual_pi_pid="$!"
  trap 'kill "$virtual_pi_pid" 2>/dev/null || true' EXIT
  retry_until_seconds_passed "$BOOT_TIMEOUT_SECONDS" virtual_pi_ssh true 2>/dev/null
  virtual_pi_ssh cloud-init status --wait >/dev/null || true
}

function deploy {
  PATH="$VIRTUAL_PI_DIR/bin:$PATH" "$repo/scripts/deploy-to-pi.sh" virtual-pi
}

function shut_down {
  info "Shutting down the virtual Pi"
  virtual_pi_ssh sudo systemctl poweroff || true
  wait "$virtual_pi_pid"
}

function virtual_pi_ssh {
  "$VIRTUAL_PI_DIR/bin/ssh" virtual-pi "$@"
}

main "$@"
