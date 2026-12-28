#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

readonly ARTWORK_REPOSITORY="https://github.com/UnluckyForSome/PSX1G1B1C1D.git"
export ARTWORK_URL="https://raw.githubusercontent.com/UnluckyForSome/PSX1G1B1C1D/main"
readonly METADATA_URL="https://raw.githubusercontent.com/libretro/libretro-database/master/metadat/Sony%20-%20PlayStation.dat"
readonly LIBRARY_DIR="$repo/test-library"
export ARTWORK_DIR="$LIBRARY_DIR/source/artwork"
readonly ARTWORK_INDEX="$LIBRARY_DIR/source/artwork-index.git"
readonly PARALLEL_DOWNLOADS=8
readonly METADATA_FILE="$LIBRARY_DIR/source/metadata.dat"

function main {
  require_command git
  require_command xargs
  require_command curl
  require_command cargo

  mkdir -p "$LIBRARY_DIR/source"
  fetch_artwork
  fetch_metadata
  import_library
}

function fetch_artwork {
  info "Fetching artwork, about 2.8 GB on the first run"
  if [[ ! -d "$ARTWORK_INDEX" ]]; then
    git clone --quiet --bare --depth 1 --filter=blob:none "$ARTWORK_REPOSITORY" "$ARTWORK_INDEX"
  fi
  export -f download_missing url_encode_path
  list_artwork \
    | xargs -0 -n 20 -P "$PARALLEL_DOWNLOADS" bash -c 'download_missing "$@"' download_missing
}

function list_artwork {
  git -C "$ARTWORK_INDEX" ls-tree -r -z --name-only HEAD \
    library/2dbox library/2dbox-lq library/disc library/disc-lq
}

function download_missing {
  local path
  for path in "$@"; do
    local file="$ARTWORK_DIR/$path"
    if [[ ! -f "$file" ]]; then
      mkdir -p "$( dirname "$file" )"
      curl --fail --silent --show-error --location --globoff --retry 3 \
        --output "$file.part" "$ARTWORK_URL/$( url_encode_path "$path" )" \
        && mv "$file.part" "$file" \
        || return 1
    fi
  done
}

function url_encode_path {
  sed -e 's/%/%25/g' -e 's/ /%20/g' -e 's/#/%23/g' -e 's/?/%3F/g' <<< "$1"
}

function fetch_metadata {
  info "Fetching metadata"
  curl --fail --silent --show-error --location --output "$METADATA_FILE" "$METADATA_URL"
}

function import_library {
  cd "$repo/importer"
  cargo run --release -- test-library "$ARTWORK_DIR/library" "$METADATA_FILE" "$LIBRARY_DIR"
}

main "$@"
