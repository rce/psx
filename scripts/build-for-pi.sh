#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"

readonly BUILD_IMAGE="psx-pi-build"

function main {
  require_docker

  info "Building the launcher for the Pi"
  docker build --quiet --platform linux/arm64 --tag "$BUILD_IMAGE" "$repo/pi" >/dev/null
  docker run --rm --platform linux/arm64 \
    --volume "$repo:/repo" \
    --volume psx-pi-cargo:/usr/local/cargo/registry \
    --env CARGO_TARGET_DIR=/repo/target/pi \
    --workdir /repo/library \
    "$BUILD_IMAGE" cargo build --release --locked
}

main "$@"
