#!/bin/sh
# Stage 7.2 check: the TypeScript gtm-pages Worker (Node repo's cloudflare/pages) and the Rust one (crates/edge), each
# under `wrangler dev --local` (offline, no Cloudflare account) with the same R2 pages and a fake app, get the same
# requests; answers and what the app receives must match. Needs a wrangler that runs worker-build 0.9 output (4.172
# works on Node 22.14). Usage: WRANGLER=/path/to/wrangler OSS_REF=/path/to/.oss-ref sh contracts/edge/run.sh [work dir]
set -eu
HERE=$(cd "$(dirname "$0")" && pwd); ROOT=$(cd "$HERE/../.." && pwd)
W=${WRANGLER:?set WRANGLER}; REF=${OSS_REF:?set OSS_REF}; WORK=${1:-$(mktemp -d)}
export WRANGLER_SEND_METRICS=false
(cd "$ROOT/crates/edge" && worker-build --release >/dev/null)
rm -rf "$WORK" && mkdir -p "$WORK/ts/cloudflare" "$WORK/ts/lib" "$WORK/rs"
cp -R "$REF/cloudflare/pages" "$WORK/ts/cloudflare/" && cp "$REF/lib/lp-edge-route.ts" "$WORK/ts/lib/"
cp -R "$ROOT/crates/edge/build" "$WORK/rs/"
for d in ts/cloudflare/pages rs; do
  main=src/index.ts; [ "$d" = rs ] && main=build/worker/shim.mjs
  cat > "$WORK/$d/wrangler.jsonc" <<J
{ "name": "gtm-pages", "main": "$main", "compatibility_date": "2026-10-01",
  "vars": { "APP_ORIGIN": "http://127.0.0.1:3872", "OWN_ZONE": "own.test", "PAGES_HOST": "127.0.0.1" },
  "r2_buckets": [{ "binding": "PAGES", "bucket_name": "lp-bucket" }] }
J
  echo 'LP_EDGE_KEY=edge-test-key' > "$WORK/$d/.dev.vars"
done
node "$HERE/seed.mjs" "$WORK/seed"
while IFS="$(printf '\t')" read -r k f; do
  for d in ts/cloudflare/pages rs; do (cd "$WORK/$d" && "$W" r2 object put "lp-bucket/$k" --file "$f" --local --persist-to .state >/dev/null 2>&1); done
done < "$WORK/seed/list.tsv"
node "$HERE/fake-app.mjs" "$WORK/app.log" & APP=$!
(cd "$WORK/ts/cloudflare/pages" && exec "$W" dev --local --port 3870 --inspector-port 9270 --ip 127.0.0.1 --persist-to .state >"$WORK/ts.log" 2>&1) & TS=$!
(cd "$WORK/rs" && exec "$W" dev --local --port 3871 --inspector-port 9271 --ip 127.0.0.1 --persist-to .state >"$WORK/rs.log" 2>&1) & RS=$!
trap 'kill $APP $TS $RS 2>/dev/null' EXIT
for i in $(seq 90); do curl -s -o /dev/null 127.0.0.1:3870 && curl -s -o /dev/null 127.0.0.1:3871 && break; sleep 1; done
node "$HERE/suite.mjs" "$WORK/app.log"
