#!/bin/sh
# Replay build: fresh mock-only Node (contracts/oss-build.sh) on PORT+100, the Rust gateway on PORT in front of it.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
NODE_PORT=$((PORT + 100))
PORT=$NODE_PORT "$ROOT/contracts/oss-build.sh" &
NODE=$!
trap 'kill -TERM $NODE 2>/dev/null; kill -TERM $GW 2>/dev/null; wait' EXIT INT TERM
env -i PATH="$PATH" PORT="$PORT" UPSTREAM="http://127.0.0.1:$NODE_PORT" "$ROOT/target/release/gtm-server" &
GW=$!
wait $NODE
