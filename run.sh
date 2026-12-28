#!/usr/bin/env bash
set -o errexit -o nounset -o pipefail
source "$( cd "$( dirname "${BASH_SOURCE[0]}" )" && pwd )/scripts/lib/common-functions.sh"

function main {
  "$repo/scripts/run-library.sh"
}

main "$@"
