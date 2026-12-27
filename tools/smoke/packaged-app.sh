#!/bin/bash
# Packaged-app smoke: launch the built Mac app (the .app, with its own bundled Postgres, migrations, Info.plist and
# entitlements) on a fresh empty data folder, wait for the server's ready line and for the window to load the app,
# let it quit itself the normal way, and check nothing crashed. Never touches the owner's data: the data folder is a
# new temp folder, the keychain is off (GTM_KEYCHAIN=off), usage counts are off.
#
#   tools/smoke/packaged-app.sh "<path>/GTM Engineers.app"   [seconds to wait, default 120]
#   tools/smoke/packaged-app.sh <path>/gtm-desktop            (a bare debug binary: set GTM_PG_DIR and GTM_MIGRATIONS_DIR)
#
# It runs the app's own smoke mode (--smoke): the same start-up as a normal launch with the window kept hidden, and it
# quits through the app's normal exit (server, worker and database stopped). Exit 0 = passed.
set -uo pipefail
APP=${1:?usage: packaged-app.sh <path to .app or gtm-desktop> [seconds]}
WAIT=${2:-120}
if [ -d "$APP" ]; then
  EXE_NAME=$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$APP/Contents/Info.plist" 2>/dev/null || echo gtm-desktop)
  EXE="$APP/Contents/MacOS/$EXE_NAME"
else
  EXE=$APP
fi
[ -x "$EXE" ] || { echo "FAIL: no app program at $EXE"; exit 1; }
WORK=$(mktemp -d "${TMPDIR:-/tmp}/gtm-smoke.XXXXXX")
DATA="$WORK/data"
LOG="$WORK/app.log"
REPORTS="$HOME/Library/Logs/DiagnosticReports"
touch "$WORK/started"
fail() { echo "FAIL: $*"; echo "--- last lines of the app's output ($LOG)"; tail -40 "$LOG"; cleanup; exit 1; }
cleanup() {
  [ -n "${PID:-}" ] && kill -0 "$PID" 2>/dev/null && kill -TERM "$PID" 2>/dev/null
  # A database the app left behind on this temp folder (only ever this folder's).
  for p in $(pgrep -f "postgres -D $DATA" 2>/dev/null); do kill -QUIT "$p" 2>/dev/null; done
  [ -z "${SMOKE_KEEP:-}" ] && rm -rf "$WORK"
}

echo "Launching $EXE on an empty data folder ($DATA)"
GTM_KEYCHAIN=off GTM_TELEMETRY=off GTM_DESKTOP_DATA="$DATA" GTM_SMOKE_SECS=3 \
  "$EXE" --smoke "--data=$DATA" >"$LOG" 2>&1 &
PID=$!

ready=0; loaded=0
for _ in $(seq 1 $((WAIT * 2))); do
  grep -q "gtm desktop: app on http://127.0.0.1:" "$LOG" && ready=1
  grep -q "gtm desktop: page loaded after" "$LOG" && loaded=1
  kill -0 "$PID" 2>/dev/null || break
  [ $ready = 1 ] && [ $loaded = 1 ] && break
  sleep 0.5
done
kill -0 "$PID" 2>/dev/null || [ $ready = 1 ] || fail "the app quit before the server was ready"
[ $ready = 1 ] || fail "the server's ready line (\"app on http://…\") never came in ${WAIT}s"
BASE=$(grep -o "app on http://127.0.0.1:[0-9]*" "$LOG" | head -1 | sed 's/app on //')
curl -fsS -m 5 "$BASE/api/health" >/dev/null || fail "the server didn't answer $BASE/api/health"
[ $loaded = 1 ] || fail "the window never loaded the app"
PAGE=$(grep -o "page loaded after [0-9]* ms ([^)]*)" "$LOG" | head -1)
case "$PAGE" in *"127.0.0.1"*) ;; *) fail "the window loaded something else: $PAGE" ;; esac
echo "ok: server ready at $BASE; $PAGE"

# It quits by itself (smoke mode) through the normal exit.
for _ in $(seq 1 120); do kill -0 "$PID" 2>/dev/null || break; sleep 0.5; done
kill -0 "$PID" 2>/dev/null && fail "the app didn't quit within 60 s of loading"
wait "$PID"; CODE=$?
[ "$CODE" = 0 ] || fail "the app quit with exit code $CODE"
grep -q "server and worker stopped" "$LOG" || fail "the app didn't stop its server, worker and database cleanly"
grep -qi "panicked at" "$LOG" && fail "a panic in the app's output"
pgrep -f "postgres -D $DATA" >/dev/null && fail "the app's database is still running after quit"
NEW=$(find "$REPORTS" -maxdepth 1 -newer "$WORK/started" \( -iname '*gtm-desktop*' -o -iname '*GTM Engineers*' \) 2>/dev/null)
[ -z "$NEW" ] || fail "crash report(s) appeared: $NEW"
echo "PASS: launched, loaded the app, quit cleanly, no crash report"
cleanup
exit 0
