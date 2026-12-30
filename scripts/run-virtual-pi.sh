#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/lib/common-functions.sh"
source "$repo/scripts/lib/virtual-pi.sh"

function main {
  require_command qemu-system-aarch64
  require_docker
  require_virtual_pi_stopped
  [[ -f "$VIRTUAL_PI_DIR/sdcard.img" ]] || fatal "Run ./scripts/deploy-to-virtual-pi.sh first. Aborting."

  run_virtual_pi coreaudio,out.buffer-count=2 -display cocoa,zoom-to-fit=on
}

main "$@"
