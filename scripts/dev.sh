#!/usr/bin/env bash
# Starts the gateway plus one `trunk serve` per micro-frontend.
# Open http://localhost:8080 (the gateway), NOT the Trunk ports.
#
#   ./scripts/dev.sh            everything
#   ./scripts/dev.sh orders     the gateway + shell + only the named apps
#
# Why the warm-up step: four `trunk serve` processes would all fight over the
# same Cargo build lock and the first build takes many minutes. We compile every
# frontend ONCE in a single cargo invocation (parallel, one lock), then start
# the dev servers, which then find everything cached.
set -euo pipefail
set -m   # job control: each background job gets its own process group, so we can stop it as a unit
cd "$(dirname "$0")/.."

export JWT_SECRET="${JWT_SECRET:-dev-only-secret-dev-only-secret-0123456789}"
export RUST_LOG="${RUST_LOG:-gateway=debug,tower_http=info}"

command -v trunk >/dev/null || { echo "trunk is not installed: cargo install trunk --locked" >&2; exit 1; }
rustup target list --installed | grep -q wasm32-unknown-unknown || rustup target add wasm32-unknown-unknown

selected=("$@")
want() { [ ${#selected[@]} -eq 0 ] || [[ " ${selected[*]} " == *" $1 "* ]]; }

apps=()
for app in orders analytics users; do want "$app" && apps+=("$app"); done

# Two Trunk processes building the same app delete each other's staging folder
# ("Build failure ... No such file or directory"). Never start on top of an old run.
port_in_use() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
busy=()
for p in 4100 8080; do port_in_use "$p" && busy+=("$p"); done
declare -A app_ports=([orders]=4101 [analytics]=4102 [users]=4103)
for app in "${apps[@]}"; do port_in_use "${app_ports[$app]}" && busy+=("${app_ports[$app]}"); done
if [ ${#busy[@]} -gt 0 ]; then
  echo "!! Port(s) ${busy[*]} already in use: a previous dev.sh is still running." >&2
  echo "   Stop it first:  pkill -f 'trunk serve'; pkill -f 'target/debug/gateway'" >&2
  exit 1
fi
# Leftovers from a crashed build.
rm -rf shell/dist/.stage apps/*/dist/.stage

pkgs=(-p shell)
for app in "${apps[@]}"; do pkgs+=(-p "$app"); done

echo "==> Compiling frontends once (first run takes a few minutes)..."
cargo build --target wasm32-unknown-unknown "${pkgs[@]}"

pids=()

# Ctrl+C (or any exit) stops EVERYTHING this script started. Each dev server is its own
# process group (set -m), so we also stop what Trunk spawned (cargo, wasm-bindgen).
# Polite TERM first, then KILL for anything that does not leave within ~5 seconds.
stopped=0
cleanup() {
  [ "$stopped" -eq 1 ] && return
  stopped=1
  trap - EXIT INT TERM
  [ ${#pids[@]} -gt 0 ] || return 0
  echo
  echo "==> Stopping dev servers..."
  for pid in "${pids[@]}"; do kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true; done
  for _ in $(seq 1 50); do
    alive=0
    for pid in "${pids[@]}"; do kill -0 "$pid" 2>/dev/null && alive=1; done
    [ "$alive" -eq 0 ] && break
    sleep 0.1
  done
  for pid in "${pids[@]}"; do kill -KILL -- "-$pid" 2>/dev/null || kill -KILL "$pid" 2>/dev/null || true; done
  echo "==> Stopped."
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Starts ONE `trunk serve`, then waits until it is listening before moving on.
# Starting them one by one avoids Cargo lock contention, and the first start
# also lets Trunk download its helper tools (wasm-bindgen, wasm-opt) in peace.
# A slow laptop is fine: set DEV_TIMEOUT (seconds, default 1800) to wait longer.
start_and_wait() {
  local name=$1 dir=$2 port=$3
  local limit=${DEV_TIMEOUT:-1800}
  echo "==> Starting $name (trunk serve on :$port)..."
  ( cd "$dir" && exec trunk serve ) &
  local pid=$!
  pids+=("$pid")
  local waited=0
  while [ "$waited" -lt "$limit" ]; do
    if (exec 3<>"/dev/tcp/127.0.0.1/$port") 2>/dev/null; then
      echo "    $name is up"
      return 0
    fi
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "!! trunk for $name exited before it started listening. The error is printed above." >&2
      return 1
    fi
    sleep 1
    waited=$((waited + 1))
  done
  echo "!! $name is not listening on :$port after ${limit}s (raise DEV_TIMEOUT to wait longer)." >&2
  return 1
}

start_and_wait shell shell 4100
for app in "${apps[@]}"; do
  start_and_wait "$app" "apps/$app" "${app_ports[$app]}"
done

echo "==> All frontends are up. Starting the gateway: open http://localhost:8080"
cargo run -p gateway
