#!/bin/bash
# Stop from outside: launch the app on a fresh empty data folder, wait until its server is ready (Postgres running),
# send SIGTERM (or SIGINT), and check the app ends by itself through its normal exit and leaves no Postgres behind on
# that folder. Never touches the owner's data: a new temp folder, keychain off, usage counts off.
#
#   tools/smoke/signal-stop.sh <path>/gtm-desktop [TERM|INT] [seconds to wait, default 120]
#   (a bare debug binary needs GTM_PG_DIR and GTM_MIGRATIONS_DIR; a .app works too)
# Exit 0 = passed.
set -uo pipefail
APP=${1:?usage: signal-stop.sh <path to .app or gtm-desktop> [TERM|INT] [seconds]}
SIG=${2:-TERM}
WAIT=${3:-120}
if [ -d "$APP" ]; then
  EXE_NAME=$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$APP/Contents/Info.plist" 2>/dev/null || echo gtm-desktop)
  EXE="$APP/Contents/MacOS/$EXE_NAME"
else
  EXE=$APP
fi
[ -x "$EXE" ] || { echo "FAIL: no app program at $EXE"; exit 1; }
WORK=$(mktemp -d "${TMPDIR:-/tmp}/gtm-signal.XXXXXX")
DATA="$WORK/data"
LOG="$WORK/app.log"
pg_pids() { pgrep -f "postgres -D $DATA/postgres" 2>/dev/null; }
cleanup() {
  [ -n "${PID:-}" ] && kill -0 "$PID" 2>/dev/null && kill -KILL "$PID" 2>/dev/null
  for p in $(pg_pids); do kill -QUIT "$p" 2>/dev/null; done
  [ -z "${SMOKE_KEEP:-}" ] && rm -rf "$WORK"
}
fail() { echo "FAIL: $*"; echo "--- last lines of the app's output ($LOG)"; tail -30 "$LOG"; cleanup; exit 1; }

echo "Launching $EXE on an empty data folder ($DATA)"
# --hidden and a walk pair code (debug builds): no window, no backup-code or other native dialog over the screen;
# the server, worker and database start as in a normal launch.
GTM_KEYCHAIN=off GTM_TELEMETRY=off GTM_DESKTOP_DATA="$DATA" GTM_WALK_PAIR=$(openssl rand -hex 16) \
  "$EXE" --hidden "--data=$DATA" >"$LOG" 2>&1 &
PID=$!
ready=0
for _ in $(seq 1 $((WAIT * 2))); do
  grep -q "gtm desktop: app on http://127.0.0.1:" "$LOG" && { ready=1; break; }
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.5
done
[ $ready = 1 ] || fail "the server's ready line never came in ${WAIT}s"
[ -n "$(pg_pids)" ] || fail "no Postgres running on $DATA/postgres after the server was ready"
echo "ok: ready, Postgres running (pid $(pg_pids | head -1)); sending SIG$SIG to the app (pid $PID)"

kill -"$SIG" "$PID"
for _ in $(seq 1 120); do kill -0 "$PID" 2>/dev/null || break; sleep 0.5; done
kill -0 "$PID" 2>/dev/null && fail "the app was still running 60 s after SIG$SIG"
wait "$PID"; CODE=$?
for _ in $(seq 1 10); do [ -z "$(pg_pids)" ] && break; sleep 0.5; done
[ -z "$(pg_pids)" ] || fail "Postgres still running on $DATA/postgres after the app ended (SIG$SIG)"
grep -q "SIG$SIG: stopping as Quit does" "$LOG" || fail "the app didn't take the SIG$SIG path"
grep -q "database in" "$LOG" || fail "no 'database in … ms' line: the normal exit didn't run"
echo "ok: SIG$SIG → app exited ($CODE), $(grep -o 'server and worker stopped.*' "$LOG" | tail -1); no Postgres left"
cleanup
echo "PASSED"
