#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

readonly STAGING_DIR="psx-setup"

function main {
  local -r host="${1:-}"
  [[ -n "$host" ]] || fatal "Usage: $0 <user>@<pi address>"
  require_command ssh
  require_command rsync

  "$repo/scripts/build-for-pi.sh"
  copy_to_pi "$host"
  info "Setting up $host"
  ssh -t "$host" "sudo ./$STAGING_DIR/setup-pi.sh"
}

function copy_to_pi {
  local -r host="$1"
  info "Copying files to $host"
  ssh "$host" "mkdir -p $STAGING_DIR/lib"
  rsync -t "$repo/target/pi/release/library" "$host:$STAGING_DIR/launcher"
  rsync -t "$repo"/pi/*.sh "$repo/pi/psx-launcher.service" "$host:$STAGING_DIR/"
  rsync -t "$repo/scripts/lib/common-functions.sh" "$host:$STAGING_DIR/lib/"
  local -r library="$( find_game_library )"
  if [[ -n "$library" ]]; then
    rsync -rt --delete --exclude source "$library/" "$host:$STAGING_DIR/library/"
  fi
}

main "$@"
