#!/bin/sh
# The original Node app as a "build" for `rust-anything app replay`: a fresh database every
# start (the recorded cases begin from one), worker + `next start` on $PORT, everything stopped on exit.
# Same isolation as `xtask oss up`: empty HOME, no TREG_TOKEN, mock providers.
# FAKE_SERVICES=1: also the made-up outside services (contracts/fake-services/server.mjs on 127.0.0.1:3798, started here
# unless FAKE_RUNNING=1 says rust-build.sh already did), their fake keys and addresses (contracts/fake-env.txt) in the
# app's environment, and contracts/fake-services/seed.sql after the migrations. Off by default.
# OSS_REF: where the Node app lives (default <repo>/.oss-ref; a worktree without it points at the main checkout's).
set -eu
# Start from an empty environment: no API key from the calling shell may reach the app (paid calls).
if [ -z "${OSS_CLEAN_ENV:-}" ]; then exec env -i OSS_CLEAN_ENV=1 PATH="$PATH" PORT="$PORT" ${PG_BIN:+PG_BIN="$PG_BIN"} ${REPLAY_PG_PORT:+REPLAY_PG_PORT="$REPLAY_PG_PORT"} ${TMPDIR:+TMPDIR="$TMPDIR"} ${OSS_REF:+OSS_REF="$OSS_REF"} ${FAKE_SERVICES:+FAKE_SERVICES="$FAKE_SERVICES"} ${FAKE_RUNNING:+FAKE_RUNNING="$FAKE_RUNNING"} ${FAKE_LOG:+FAKE_LOG="$FAKE_LOG"} /bin/sh "$0" "$@"; fi
ROOT=$(cd "$(dirname "$0")/.." && pwd)
OSS=${OSS_REF:-$ROOT/.oss-ref}
BIN=${PG_BIN:-$ROOT/../gtm-engineers-open/node_modules/@embedded-postgres/darwin-arm64/native/bin}
PGPORT=${REPLAY_PG_PORT:-54381}
DATA=$(mktemp -d "${TMPDIR:-/tmp}/oss-replay-pg.XXXXXX")
HOMEDIR=$(mktemp -d "${TMPDIR:-/tmp}/oss-replay-home.XXXXXX")
FAKE=
FAKE_ENV=
cleanup() {
  [ -n "$FAKE" ] && kill "$FAKE" 2>/dev/null || true
  [ -n "${WEB:-}" ] && kill "$WEB" 2>/dev/null || true
  [ -n "${WORKER:-}" ] && kill "$WORKER" 2>/dev/null || true
  "$BIN/pg_ctl" -D "$DATA" stop -m immediate >/dev/null 2>&1 || true
  rm -rf "$DATA" "$HOMEDIR"
}
trap cleanup EXIT INT TERM
if [ "${FAKE_SERVICES:-}" = 1 ]; then
  FAKE_ENV=$(grep -E '^[A-Z][A-Z0-9_]*=[^ ]*$' "$ROOT/contracts/fake-env.txt" | tr '\n' ' ')
  if [ -z "${FAKE_RUNNING:-}" ]; then
    node "$ROOT/contracts/fake-services/server.mjs" >&2 &
    FAKE=$!
  fi
fi
"$BIN/initdb" -D "$DATA" -U postgres --auth=trust -E UTF8 >/dev/null
"$BIN/pg_ctl" -D "$DATA" -o "-h 127.0.0.1 -p $PGPORT" -l "$DATA.log" -w start >/dev/null
cd "$OSS"
node -e "const {Client}=require('pg');(async()=>{const c=new Client({connectionString:'postgres://postgres@127.0.0.1:$PGPORT/postgres'});await c.connect();await c.query('create database pipeline');await c.end()})()"
export DATABASE_URL="postgres://postgres@127.0.0.1:$PGPORT/pipeline" QUEUE_MODE=graphile PROVIDER_MODE=mock NEXT_TELEMETRY_DISABLED=1 HOME="$HOMEDIR"
unset TREG_TOKEN
[ -n "$FAKE_ENV" ] && export $FAKE_ENV
npx tsx pipeline/migrate.ts >/dev/null
if [ "${FAKE_SERVICES:-}" = 1 ]; then
  SEED="$ROOT/contracts/fake-services/seed.sql" node -e "const {Client}=require('pg');(async()=>{const c=new Client({connectionString:process.env.DATABASE_URL});await c.connect();await c.query(require('fs').readFileSync(process.env.SEED,'utf8'));await c.end()})()"
fi
node node_modules/.bin/tsx pipeline/worker.ts >/dev/null 2>&1 &
WORKER=$!
node node_modules/next/dist/bin/next start --port "$PORT" &
WEB=$!
wait "$WEB"
