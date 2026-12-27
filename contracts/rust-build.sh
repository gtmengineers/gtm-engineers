#!/bin/sh
# Replay build for the whole Rust port: fresh mock-only Node (contracts/oss-build.sh) on PORT+100, then the Rust
# server on PORT with EVERY Rust route on (RUST_ROUTES=all; RUST_ROUTES=csv: only those routes.csv switched) and the same database and uploads folder; everything
# else still goes to Node, pages too (SCREENS=node unless set: the replay compares Node with Rust). No keys reach either app (env -i, empty HOME, PROVIDER_MODE=mock).
# FAKE_SERVICES=1: the made-up outside services (contracts/fake-services/server.mjs, started once here) and their fake
# keys and addresses (contracts/fake-env.txt) for Node and Rust alike; see oss-build.sh. Off by default.
# Scripts, migrations and tasks come from this checkout; GTM_ROOT is only where .oss-ref (the Node app) lives.
set -eu
HERE=$(cd "$(dirname "$0")/.." && pwd)
ROOT=${GTM_ROOT:-$HERE}
BIN=${GTM_BIN:-$ROOT/target/release/gtm-server}
NODE_PORT=$((PORT + 100))
PGPORT=${REPLAY_PG_PORT:-54381}
FAKE=
FAKE_ENV=
if [ "${FAKE_SERVICES:-}" = 1 ]; then
  FAKE_ENV=$(grep -E '^[A-Z][A-Z0-9_]*=[^ ]*$' "$HERE/contracts/fake-env.txt" | tr '\n' ' ')
  env -i PATH="$PATH" ${FAKE_LOG:+FAKE_LOG="$FAKE_LOG"} node "$HERE/contracts/fake-services/server.mjs" >&2 &
  FAKE=$!
fi
env PORT=$NODE_PORT REPLAY_PG_PORT=$PGPORT OSS_REF="$ROOT/.oss-ref" ${FAKE:+FAKE_RUNNING=1} "$HERE/contracts/oss-build.sh" &
NODE=$!
GW=
WK=
trap 'kill -TERM $NODE 2>/dev/null; [ -n "$GW" ] && kill -TERM $GW 2>/dev/null; [ -n "$WK" ] && kill -TERM $WK 2>/dev/null; [ -n "$FAKE" ] && kill -TERM $FAKE 2>/dev/null; wait' EXIT INT TERM
# Rust needs the database Node creates and migrates: wait for Node to answer first.
i=0
until curl -s -o /dev/null "http://127.0.0.1:$NODE_PORT/api/health"; do
  i=$((i + 1)); [ $i -gt 600 ] && { echo "node never came up" >&2; exit 1; }; sleep 0.5
done
# Rust's own migrations on top of Node's (its job queue: pipeline.jobs, pipeline.task_owner; no task changes owner).
env -i PATH="$PATH" DATABASE_URL="postgres://postgres@127.0.0.1:$PGPORT/pipeline" MIGRATIONS_DIR="$HERE/migrations" \
  "${GTM_DB_BIN:-$(dirname "$BIN")/gtm-db}" migrate >&2
# Who runs each background task, as on a real install (contracts/tasks.csv; tasks not listed run on Rust's worker).
env -i PATH="$PATH" DATABASE_URL="postgres://postgres@127.0.0.1:$PGPORT/pipeline" \
  "${GTM_DB_BIN:-$(dirname "$BIN")/gtm-db}" tasks "${TASKS_CSV:-$HERE/contracts/tasks.csv}" >&2
HOMEDIR=$(mktemp -d "${TMPDIR:-/tmp}/rust-replay-home.XXXXXX")
env -i PATH="$PATH" HOME="$HOMEDIR" $FAKE_ENV SCREENS="${SCREENS:-node}" PORT="$PORT" UPSTREAM="http://127.0.0.1:$NODE_PORT" RUST_ROUTES="${RUST_ROUTES:-all}" NODE_ENV=production \
  DATABASE_URL="postgres://postgres@127.0.0.1:$PGPORT/pipeline" PROVIDER_MODE=mock QUEUE_MODE=graphile \
  UPLOADS_DIR="$ROOT/.oss-ref/.uploads" "$BIN" &
GW=$!
env -i PATH="$PATH" HOME="$HOMEDIR" $FAKE_ENV DATABASE_URL="postgres://postgres@127.0.0.1:$PGPORT/pipeline" PROVIDER_MODE=mock NODE_ENV=production \
  QUEUE_MODE=graphile UPLOADS_DIR="$ROOT/.oss-ref/.uploads" "$BIN" worker &
WK=$!
wait $NODE
