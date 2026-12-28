#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

readonly STAGING_DIR="psx-setup"
readonly INSTALLED_GAMES_DIR="/opt/psx/games"

function main {
  local -r host="${1:-}"
  [[ -n "$host" ]] || fatal "Usage: $0 <user>@<pi address>"
  require_command ssh
  require_command rsync

  "$repo/scripts/build-for-pi.sh"
  copy_to_pi "$host"
  info "Setting up $host"
  ssh -t "$host" "sudo ./$STAGING_DIR/setup-pi.sh"
  copy_games_to_pi "$host"
}

function copy_to_pi {
  local -r host="$1"
  info "Copying files to $host"
  ssh "$host" "mkdir -p $STAGING_DIR/lib"
  rsync -t "$repo/target/pi/release/library" "$host:$STAGING_DIR/launcher"
  rsync -t "$repo"/pi/*.sh "$repo/pi/psx-launcher.service" "$repo/pi/retroarch.cfg" \
    "$repo/pi/PCSX-ReARMed.rmp" "$repo/target/pi/pcsx_rearmed_libretro.so" "$host:$STAGING_DIR/"
  rsync -t "$repo/scripts/lib/common-functions.sh" "$host:$STAGING_DIR/lib/"
  local -r library="$( find_game_library )"
  if [[ -n "$library" ]]; then
    rsync -rt --delete --exclude source --exclude games "$library/" "$host:$STAGING_DIR/library/"
  fi
  if [[ -d "$repo/bios" ]]; then
    rsync -rt "$repo/bios/" "$host:$STAGING_DIR/bios/"
  fi
}

function copy_games_to_pi {
  local -r host="$1"
  if [[ -d "$repo/game-library/games" ]]; then
    info "Copying games to $host"
    rsync -rt --delete --partial --progress \
      --include "*/" --include "*.[cC][hH][dD]" --include "*.sbi" --exclude "*" \
      "$repo/game-library/games/" "$host:$INSTALLED_GAMES_DIR/"
  fi
}

main "$@"
