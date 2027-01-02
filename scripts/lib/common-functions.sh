export repo="$( cd "$( dirname "${BASH_SOURCE[0]}" )/../.." && pwd )"

function require_command {
  if ! command -v "$1" >/dev/null; then
    fatal "I require $1 but it's not installed. Aborting."
  fi
}

function require_docker {
  require_command docker
  docker ps >/dev/null 2>&1 || fatal "Running 'docker ps' failed. Is docker daemon running? Aborting."
}

function find_game_library {
  local library
  for library in "$repo/game-library" "$repo/test-library"; do
    if [[ -f "$library/games.tsv" ]]; then
      echo "$library"
      return
    fi
  done
}

function retry_until_seconds_passed {
  local -r timeout_seconds="$1"
  shift
  local -r command=("$@")
  local -r deadline=$(( SECONDS + timeout_seconds ))
  until "${command[@]}"; do
    if (( SECONDS > deadline )); then
      fatal "Command timed out after ${timeout_seconds} seconds: ${command[*]}"
    fi
    info "Still waiting for command to succeed: ${command[*]}"
    sleep 1
  done
}

function info {
  log "INFO" "$1"
}

function fatal {
  log "ERROR" "$1"
  exit 1
}

function log {
  local -r level="$1"
  local -r message="$2"
  local -r timestamp="$( date +"%Y-%m-%d %H:%M:%S" )"
  echo >&2 "${timestamp} ${level} ${message}"
}
