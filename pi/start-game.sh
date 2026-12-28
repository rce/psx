#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail

readonly CORE="/opt/psx/pcsx_rearmed_libretro.so"
readonly CONFIG="/opt/psx/retroarch.cfg"
readonly SAVE_DIR="/var/lib/psx"
readonly DISPLAY_CONFIG="$XDG_RUNTIME_DIR/display.cfg"

function main {
  local -r playlist="$1"
  mkdir -p "$SAVE_DIR/saves" "$SAVE_DIR/states"
  write_display_config "$playlist"
  exec retroarch --config "$CONFIG" --appendconfig "$DISPLAY_CONFIG" --libretro "$CORE" "$playlist"
}

function write_display_config {
  local -r playlist="$1"
  local refresh_rate="60"
  if [[ "$playlist" == */pal/* ]]; then
    refresh_rate="50"
  fi
  local width="0" height="0"
  local -r resolution="$( cat /sys/class/drm/card*-HDMI-*/modes 2>/dev/null | head -n 1 )"
  if [[ "$resolution" =~ ^([0-9]+)x([0-9]+)$ ]]; then
    width="${BASH_REMATCH[1]}"
    height="${BASH_REMATCH[2]}"
  fi

  cat > "$DISPLAY_CONFIG" <<CONFIG
video_fullscreen_x = "$width"
video_fullscreen_y = "$height"
video_refresh_rate = "$refresh_rate"
CONFIG
}

main "$@"
