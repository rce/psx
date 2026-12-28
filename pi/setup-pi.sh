#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

SOURCE_DIR="$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )"
readonly SOURCE_DIR
readonly INSTALL_DIR="/opt/psx"
readonly BOOT_CONFIG="/boot/firmware/config.txt"
readonly KERNEL_ARGUMENTS="/boot/firmware/cmdline.txt"
readonly CONFIG_SECTION="# PSX launcher"
readonly PACKAGES=(
  alsa-utils
  libasound2t64
  libegl1
  libgbm1
  libgl1-mesa-dri
  libgles2
  libsdl2-2.0-0
  retroarch
  rsync
)
readonly QUIET_BOOT_ARGUMENTS=(
  console=tty3
  quiet
  loglevel=3
  logo.nologo
  vt.global_cursor_default=0
  systemd.show_status=false
  rd.udev.log_level=3
  consoleblank=0
)

function main {
  require_supported_system
  install_packages
  create_launcher_user
  install_launcher
  install_emulator
  create_games_directory
  configure_firmware
  hide_boot_messages
  enable_launcher
  info "Done. Restart with 'sudo reboot' to boot into the game library"
}

function require_supported_system {
  [[ "$( id --user )" == "0" ]] || fatal "Run this with sudo. Aborting."
  [[ "$( dpkg --print-architecture )" == "arm64" ]] \
    || fatal "I require the 64-bit Raspberry Pi OS. Aborting."
  grep --quiet "^VERSION_CODENAME=trixie$" /etc/os-release \
    || fatal "I require Raspberry Pi OS based on Debian Trixie. Aborting."
  [[ -f "$BOOT_CONFIG" && -f "$KERNEL_ARGUMENTS" ]] \
    || fatal "Boot files are missing from /boot/firmware. Is this a Raspberry Pi? Aborting."
}

function install_packages {
  info "Installing packages"
  apt-get update --quiet
  DEBIAN_FRONTEND=noninteractive apt-get install --quiet --yes --no-install-recommends "${PACKAGES[@]}"
}

function create_launcher_user {
  if ! id psx >/dev/null 2>&1; then
    info "Creating user psx"
    useradd --system --no-create-home --shell /usr/sbin/nologin psx
  fi
}

function install_launcher {
  info "Installing launcher to $INSTALL_DIR"
  install -D --mode 0755 "$SOURCE_DIR/launcher" "$INSTALL_DIR/launcher.new"
  mv "$INSTALL_DIR/launcher.new" "$INSTALL_DIR/launcher"
  install --mode 0755 "$SOURCE_DIR/start-launcher.sh" "$INSTALL_DIR/start-launcher.sh"
  install --mode 0644 "$SOURCE_DIR/psx-launcher.service" /etc/systemd/system/psx-launcher.service
  if [[ -d "$SOURCE_DIR/library" ]]; then
    rsync --recursive --times --delete --exclude /games --chmod=D755,F644 "$SOURCE_DIR/library/" "$INSTALL_DIR/library/"
  fi
}

function install_emulator {
  info "Installing emulator"
  install --mode 0755 "$SOURCE_DIR/start-game.sh" "$INSTALL_DIR/start-game.sh"
  install --mode 0644 "$SOURCE_DIR/retroarch.cfg" "$INSTALL_DIR/retroarch.cfg"
  install --mode 0644 "$SOURCE_DIR/pcsx_rearmed_libretro.so" "$INSTALL_DIR/pcsx_rearmed_libretro.so"
  install -D --mode 0644 "$SOURCE_DIR/PCSX-ReARMed.rmp" "$INSTALL_DIR/remaps/PCSX-ReARMed/PCSX-ReARMed.rmp"
  mkdir -p "$INSTALL_DIR/bios"
  if [[ -d "$SOURCE_DIR/bios" ]]; then
    rsync --recursive --times --chmod=D755,F644 "$SOURCE_DIR/bios/" "$INSTALL_DIR/bios/"
  fi
}

function create_games_directory {
  install -d --mode 0755 --owner "${SUDO_USER:-root}" "$INSTALL_DIR/games"
  mkdir -p "$INSTALL_DIR/library"
  ln -sfn ../games "$INSTALL_DIR/library/games"
}

function configure_firmware {
  back_up_once "$BOOT_CONFIG"
  sed --in-place 's/^dtparam=audio=on$/dtparam=audio=off/' "$BOOT_CONFIG"
  if ! grep --quiet --line-regexp --fixed-strings "$CONFIG_SECTION" "$BOOT_CONFIG"; then
    info "Hiding the firmware splash screen"
    printf '\n[all]\n%s\ndisable_splash=1\nboot_delay=0\n' "$CONFIG_SECTION" >> "$BOOT_CONFIG"
  fi
}

function hide_boot_messages {
  back_up_once "$KERNEL_ARGUMENTS"
  local arguments
  read -r -a arguments < "$KERNEL_ARGUMENTS" || true

  local kept=()
  local argument
  for argument in "${arguments[@]}"; do
    if [[ "$argument" != "console=tty1" && " ${QUIET_BOOT_ARGUMENTS[*]} " != *" $argument "* ]]; then
      kept+=("$argument")
    fi
  done
  info "Hiding boot messages"
  echo "${kept[*]} ${QUIET_BOOT_ARGUMENTS[*]}" > "$KERNEL_ARGUMENTS.new"
  mv "$KERNEL_ARGUMENTS.new" "$KERNEL_ARGUMENTS"
}

function enable_launcher {
  info "Starting the launcher on boot"
  systemctl daemon-reload
  systemctl set-default multi-user.target
  systemctl disable getty@tty1.service
  systemctl disable NetworkManager-wait-online.service || true
  systemctl enable psx-launcher.service
}

function back_up_once {
  local -r file="$1"
  if [[ ! -f "$file.before-psx" ]]; then
    cp "$file" "$file.before-psx"
  fi
}

main "$@"
