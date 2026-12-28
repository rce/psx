#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

readonly CORE="$repo/target/mac/pcsx_rearmed_libretro.dylib"
readonly CONFIG="$repo/target/mac/retroarch.cfg"
readonly MAC_CONFIG="$repo/target/mac/retroarch-mac.cfg"
readonly REMAPS_DIR="$repo/target/mac/remaps"
readonly SAVE_DIR="$repo/saves"

function main {
  local -r playlist="$1"
  mkdir -p "$SAVE_DIR/saves" "$SAVE_DIR/states" "$REMAPS_DIR/PCSX-ReARMed"
  cp "$repo/pi/PCSX-ReARMed.rmp" "$REMAPS_DIR/PCSX-ReARMed/"
  cp "$repo/pi/retroarch.cfg" "$CONFIG"
  write_mac_config
  exec "$RETROARCH" --config "$CONFIG" --appendconfig "$MAC_CONFIG" \
    --libretro "$CORE" "$playlist"
}

function write_mac_config {
  cat > "$MAC_CONFIG" <<CONFIG
system_directory = "$repo/bios"
savefile_directory = "$SAVE_DIR/saves"
savestate_directory = "$SAVE_DIR/states"
core_options_path = "$SAVE_DIR/core-options.cfg"
input_remapping_directory = "$REMAPS_DIR"
video_driver = "glcore"
video_fullscreen = "false"
audio_driver = "coreaudio"
vrr_runloop_enable = "true"
CONFIG
}

main "$@"
