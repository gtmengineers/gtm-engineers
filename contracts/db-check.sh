#!/bin/sh
# check: Node and Rust migrate two fresh databases to the same schema, and each sees the other's as current.
set -eu
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN=${PG_BIN:-$ROOT/../gtm-engineers-open/node_modules/@embedded-postgres/darwin-arm64/native/bin}
OUT=$ROOT/contracts/db-check; mkdir -p "$OUT"
T=$(mktemp -d "${TMPDIR:-/tmp}/db-check.XXXXXX")
cleanup() { for p in 54401 54402; do "$BIN/pg_ctl" -D "$T/$p" stop -m fast >/dev/null 2>&1 || true; done; rm -rf "$T"; }
trap cleanup EXIT INT TERM
for p in 54401 54402; do
  "$BIN/initdb" -D "$T/$p" -U postgres --auth=trust >/dev/null
  "$BIN/pg_ctl" -D "$T/$p" -o "-p $p -k $T" -l "$T/$p.log" -w start >/dev/null
  (cd "$ROOT/.oss-ref" && node -e "const {Client}=require('pg');(async()=>{const c=new Client({connectionString:'postgres://postgres@127.0.0.1:$p/postgres'});await c.connect();await c.query('create database pipeline');await c.end()})()")
done
NODE_DB=postgres://postgres@127.0.0.1:54401/pipeline RUST_DB=postgres://postgres@127.0.0.1:54402/pipeline
clean() { env -i PATH="$PATH" HOME="$T" "$@"; }
(cd "$ROOT/.oss-ref" && clean DATABASE_URL=$NODE_DB node node_modules/.bin/tsx pipeline/migrate.ts) > "$OUT/node-migrate.log" 2>&1
DB="$ROOT/target/debug/gtm-db"
clean DATABASE_URL=$RUST_DB MIGRATIONS_DIR="$ROOT/migrations" "$DB" migrate > "$OUT/rust-migrate.log"
clean DATABASE_URL=$NODE_DB "$DB" snapshot > "$OUT/node.schema"
clean DATABASE_URL=$RUST_DB "$DB" snapshot > "$OUT/rust.schema"
echo "schema lines: node $(wc -l < "$OUT/node.schema") rust $(wc -l < "$OUT/rust.schema")"
if diff "$OUT/node.schema" "$OUT/rust.schema" > "$OUT/schema.diff"; then echo "schemas identical"; else echo "SCHEMAS DIFFER: $(wc -l < "$OUT/schema.diff") lines in schema.diff"; fi
echo "rust reads node db: $(clean DATABASE_URL=$NODE_DB MIGRATIONS_DIR="$ROOT/migrations" "$DB" status)"
echo "rust re-run on node db: $(clean DATABASE_URL=$NODE_DB MIGRATIONS_DIR="$ROOT/migrations" "$DB" migrate | tail -1)"
echo "node re-run on rust db: $(cd "$ROOT/.oss-ref" && clean DATABASE_URL=$RUST_DB node node_modules/.bin/tsx pipeline/migrate.ts 2>&1 | tail -1)"
