#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail

readonly GAME_LIBRARY_DIR="/opt/psx/library"
readonly SOUND_TIMEOUT_SECONDS=5

function main {
  wait_for_display
  wait_for_sound

  if [[ -f "$GAME_LIBRARY_DIR/games.tsv" ]]; then
    export GAME_LIBRARY="$GAME_LIBRARY_DIR"
  fi
  export START_GAME_COMMAND="/opt/psx/start-game.sh"
  exec /opt/psx/launcher
}

function wait_for_display {
  until grep --quiet --line-regexp connected /sys/class/drm/card*-HDMI-*/status 2>/dev/null; do
    sleep 0.1
  done
}

function wait_for_sound {
  local -r deadline=$(( SECONDS + SOUND_TIMEOUT_SECONDS ))
  until compgen -G "/dev/snd/pcmC*p" >/dev/null || (( SECONDS >= deadline )); do
    sleep 0.1
  done
}

main "$@"
