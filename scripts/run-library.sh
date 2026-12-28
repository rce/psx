#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

function main {
  require_command cargo
  require_sdl2_on_macos

  use_imported_library
  use_retroarch_on_macos

  cd "$repo/library"
  cargo run --release
}

function use_imported_library {
  export GAME_LIBRARY="${GAME_LIBRARY:-$( find_game_library )}"
  if [[ -z "$GAME_LIBRARY" ]]; then
    unset GAME_LIBRARY
    info "Showing placeholder cats. Run scripts/fetch-test-library.sh for real artwork"
  fi
}

function use_retroarch_on_macos {
  export RETROARCH="${RETROARCH:-/Applications/RetroArch.app/Contents/MacOS/RetroArch}"
  if [[ "$( uname )" != "Darwin" ]]; then
    return
  fi
  if [[ -x "$RETROARCH" ]]; then
    "$repo/scripts/build-mac-core.sh"
    export START_GAME_COMMAND="$repo/scripts/start-game-on-mac.sh"
  else
    info "Games can't be played without RetroArch. Run 'brew install --cask retroarch-metal'"
  fi
}

function require_sdl2_on_macos {
  if [[ "$( uname )" == "Darwin" && ! -e /opt/homebrew/lib/libSDL2.dylib ]]; then
    fatal "I require SDL2 but it's not installed. Run 'brew install sdl2'. Aborting."
  fi
}

main "$@"
