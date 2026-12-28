#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

readonly CORE_REPOSITORY="https://github.com/libretro/pcsx_rearmed"
readonly SOURCE_DIR="$repo/target/mac/pcsx_rearmed"
readonly CORE="$repo/target/mac/pcsx_rearmed_libretro.dylib"

function main {
  require_command git
  require_command make
  require_command cc

  local -r commit="$( sed -n 's/^ARG PCSX_REARMED_COMMIT=//p' "$repo/pi/Dockerfile" )"
  if [[ -f "$CORE" && "$( cat "$CORE.commit" 2>/dev/null )" == "$commit" ]]; then
    return
  fi
  info "Building the emulator"
  fetch_source "$commit"
  make -C "$SOURCE_DIR" -f Makefile.libretro -j "$( sysctl -n hw.ncpu )" >"$SOURCE_DIR/build.log" 2>&1 \
    || fatal "Building the emulator failed. See $SOURCE_DIR/build.log"
  cp "$SOURCE_DIR/pcsx_rearmed_libretro.dylib" "$CORE"
  echo "$commit" > "$CORE.commit"
}

function fetch_source {
  local -r commit="$1"
  git init --quiet "$SOURCE_DIR"
  cd "$SOURCE_DIR"
  git fetch --quiet --depth 1 "$CORE_REPOSITORY" "$commit"
  git checkout --quiet FETCH_HEAD
  git submodule update --quiet --init --recursive --depth 1
}

main "$@"
