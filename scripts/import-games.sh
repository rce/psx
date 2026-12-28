#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

export COVER_URL="https://raw.githubusercontent.com/xlenore/psx-covers/main/covers/default"
export COVER_DIR="$repo/game-library/source/covers"
readonly ARTWORK_DIR="$repo/test-library/source/artwork/library"
readonly METADATA_FILE="$repo/test-library/source/metadata.dat"
readonly PARALLEL_DOWNLOADS=8

function main {
  local -r games_dir="$( absolute_path "${1:-$repo/rom}" )"
  require_command cargo
  require_command curl
  require_command xargs
  if [[ ! -d "$ARTWORK_DIR" || ! -f "$METADATA_FILE" ]]; then
    fatal "Artwork is missing. Run scripts/fetch-test-library.sh first."
  fi

  cd "$repo/importer"
  cargo build --release
  fetch_covers "$games_dir"
  ln -sfn "$games_dir" "$repo/game-library/games"
  run_importer own-games "$games_dir" "$COVER_DIR" "$ARTWORK_DIR" "$METADATA_FILE" "$repo/game-library"
}

function absolute_path {
  [[ -d "$1" ]] || fatal "No such directory: $1"
  ( cd "$1" && pwd )
}

function fetch_covers {
  local -r games_dir="$1"
  info "Fetching covers"
  mkdir -p "$COVER_DIR"
  export -f download_missing_cover info log
  run_importer serials "$games_dir" \
    | xargs -n 1 -P "$PARALLEL_DOWNLOADS" bash -c 'download_missing_cover "$@"' download_missing_cover
}

function download_missing_cover {
  local -r serial="$1"
  local -r file="$COVER_DIR/$serial.jpg"
  [[ ! -f "$file" ]] || return 0

  local status
  status="$( curl --silent --show-error --location --retry 3 \
    --write-out "%{http_code}" --output "$file.part" "$COVER_URL/$serial.jpg" )" || return 1
  case "$status" in
    "200")
      mv "$file.part" "$file"
      ;;
    "404")
      rm -f "$file.part"
      info "No cover for $serial"
      ;;
    *)
      rm -f "$file.part"
      info "Fetching the cover for $serial failed with status $status"
      return 1
      ;;
  esac
}

function run_importer {
  "$repo/importer/target/release/importer" "$@"
}

main "$@"
