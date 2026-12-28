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

function require_env {
  local -r name="$1"
  if [[ -z "${!name:-}" ]]; then
    fatal "Environment variable $name must be set. Aborting."
  fi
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

function wait_for_port {
  local -r host="$1"
  local -r port="$2"
  while ! nc -z "$host" "$port" >/dev/null 2>&1; do
    info "Waiting for $host:$port..."
    sleep 1
  done
}

function wait_for_port_from_compose {
  local -r service="$1"
  local -r port="$2"
  cd "$repo"
  while ! docker compose port "$service" "$port" >/dev/null 2>&1; do
    info "Waiting for $service to publish port $port..."
    sleep 1
  done
}

function wait_for_container_to_be_healthy {
  local -r container="$1"
  while [ "$( docker inspect -f '{{.State.Health.Status}}' "$container" 2>/dev/null )" != "healthy" ]; do
    info "Waiting for $container to be healthy..."
    sleep 2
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
