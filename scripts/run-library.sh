#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

function main {
  require_command cargo
  require_sdl2_on_macos

  use_test_library_if_fetched

  cd "$repo/library"
  cargo run --release
}

function use_test_library_if_fetched {
  if [[ -f "$repo/test-library/games.tsv" ]]; then
    export GAME_LIBRARY="$repo/test-library"
  else
    info "Showing placeholder cats. Run scripts/fetch-test-library.sh for real artwork"
  fi
}

function require_sdl2_on_macos {
  if [[ "$( uname )" == "Darwin" && ! -e /opt/homebrew/lib/libSDL2.dylib ]]; then
    fatal "I require SDL2 but it's not installed. Run 'brew install sdl2'. Aborting."
  fi
}

main "$@"
