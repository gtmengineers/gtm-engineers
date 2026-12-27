#!/bin/sh
# Replay build against the chat-first app's recordings (contracts/replay/pa-*): a fresh Postgres on REPLAY_PG_PORT,
# Rust's migrations and first company, then the Rust server alone on PORT (no Node behind it), set up as
# `cargo xtask pa up` ran the app: its own sign-in, live mode, mock data, the demo writer, owner@example.com as the
# first company's owner. APP_URL is the recorded app's address, so links in answers read the same. No keys (env -i).
set -eu
HERE=$(cd "$(dirname "$0")/.." && pwd)
BIN=${GTM_BIN:-$HERE/target/release/gtm-server}
PGB=${PG_BIN:-$HERE/../gtm-engineers-open/node_modules/@embedded-postgres/darwin-arm64/native/bin}
PGPORT=${REPLAY_PG_PORT:-54393}
DATA=$(mktemp -d "${TMPDIR:-/tmp}/pa-rust-pg.XXXXXX")
HOMEDIR=$(mktemp -d "${TMPDIR:-/tmp}/pa-rust-home.XXXXXX")
UP=$(mktemp -d "${TMPDIR:-/tmp}/pa-rust-files.XXXXXX")
"$PGB/initdb" -D "$DATA/pg" -U postgres --auth=trust -E UTF8 >/dev/null
"$PGB/pg_ctl" -D "$DATA/pg" -o "-h 127.0.0.1 -p $PGPORT" -l "$DATA/pg.log" -w start >/dev/null
SRV=
trap '[ -n "$SRV" ] && kill -TERM $SRV 2>/dev/null; wait; "$PGB/pg_ctl" -D "$DATA/pg" -m immediate stop >/dev/null 2>&1; rm -rf "$DATA" "$HOMEDIR" "$UP"' EXIT INT TERM
DB="postgres://postgres@127.0.0.1:$PGPORT/postgres"
set -- PATH="$PATH" HOME="$HOMEDIR" DATABASE_URL="$DB" MIGRATIONS_DIR="$HERE/migrations" AUTH_MODE=local APP_MODE=live \
  NODE_ENV=production APP_URL=http://127.0.0.1:3660 ADMIN_EMAILS=owner@example.com COMPANY_NAME="My company" \
  DESKTOP_LOCAL=1 GTM_DESKTOP=1 ABM_SECRET_KEY=replay-abm-secret-key-0000000000000000 \
  GEN_KEYS_SECRET=replay-gen-keys-secret-00000000000000 WRITER=demo SIGNIN_LINK_ON_SCREEN=1 PROVIDER_MODE=mock \
  UPLOADS_DIR="$UP" GTM_TELEMETRY=off
env -i "$@" "$BIN" migrate >&2
env -i "$@" PORT="$PORT" UPSTREAM=off SCREENS=rust RUST_ROUTES=all "$BIN" &
SRV=$!
wait $SRV
