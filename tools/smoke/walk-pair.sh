#!/bin/bash
# Walk test builds stay off the owner's screen and the idle app doesn't keep starting AI command-line tools.
#
# test copies of the app popped up on the owner's screen (two "Save your backup code" dialogs, keychain prompts).
#   A debug build started with GTM_WALK_PAIR (and NOT --hidden) must open no window and no native dialog, and must
#   leave the backup code in backup-code.txt (this user only) instead of showing it.
# (open) the app starts 6-10 CLI processes every minute to check the AIs. Fake claude/codex/agy/gemini/opencode
#   count their starts; after the first round, an idle app may start at most one more round in IDLE_SECS.
#   Known failing until the fix lands: reported, not counted, unless STRICT_IDLE=1. IDLE_SECS=0 skips it.
#
#   tools/smoke/walk-pair.sh <path>/gtm-desktop [seconds to wait for start, default 120]
#   (a bare debug binary needs GTM_PG_DIR and GTM_MIGRATIONS_DIR)
# Never touches the owner's data: a new temp folder and HOME, keychain off, usage counts off, no real AI CLI on PATH.
# Exit 0 = passed.
set -uo pipefail
EXE=${1:?usage: walk-pair.sh <path to gtm-desktop> [seconds]}
WAIT=${2:-120}
IDLE=${IDLE_SECS:-130}
HERE=$(cd "$(dirname "$0")" && pwd)
[ -x "$EXE" ] || { echo "FAIL: no app program at $EXE"; exit 1; }
WORK=$(mktemp -d "${TMPDIR:-/tmp}/gtm-walkpair.XXXXXX")
DATA="$WORK/data"; LOG="$WORK/app.log"; SHIMS="$WORK/bin"; STARTS="$WORK/cli-starts"
mkdir -p "$SHIMS" "$WORK/home"; : >"$STARTS"
pg_pids() { pgrep -f "postgres -D $DATA/postgres" 2>/dev/null; }
cleanup() {
  [ -n "${PID:-}" ] && kill -0 "$PID" 2>/dev/null && { kill -TERM "$PID" 2>/dev/null; for _ in $(seq 1 60); do kill -0 "$PID" 2>/dev/null || break; sleep 0.5; done; kill -KILL "$PID" 2>/dev/null; }
  for p in $(pg_pids); do kill -QUIT "$p" 2>/dev/null; done
  [ -z "${SMOKE_KEEP:-}" ] && rm -rf "$WORK"
}
fail() { echo "FAIL: $*"; echo "--- last lines of the app's output ($LOG)"; tail -30 "$LOG"; cleanup; exit 1; }

# Fake AI command-line tools: each start is counted; they say they're installed and signed in.
for n in claude codex agy gemini opencode; do
  cat >"$SHIMS/$n" <<EOF
#!/bin/sh
echo "$n \$*" >>"$STARTS"
case "\$*" in
  *--version*) echo "1.0.0 (fake)";;
  *status*) echo '{"loggedIn":true}'; echo "Logged in";;
  *) echo '{}';;
esac
EOF
  chmod +x "$SHIMS/$n"
done

# The app's on-screen windows (layer 0-20: normal windows, panels, dialogs; the menu bar item is layer 25).
windows() {
  osascript -l JavaScript - "$1" <<'JS' 2>/dev/null
ObjC.import('CoreGraphics');
function run(argv) {
  var pid = parseInt(argv[0]), n = 0;
  var list = ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, $.kCGNullWindowID));
  for (var i = 0; i < list.count; i++) {
    var w = list.objectAtIndex(i);
    if (ObjC.unwrap(w.objectForKey('kCGWindowOwnerPID')) !== pid) continue;
    var layer = ObjC.unwrap(w.objectForKey('kCGWindowLayer'));
    if (layer >= 0 && layer <= 20) n++;
  }
  return String(n);
}
JS
}

echo "Launching $EXE with GTM_WALK_PAIR on an empty data folder ($DATA), no --hidden"
env -i PATH="$SHIMS:/usr/bin:/bin:/usr/sbin:/sbin" HOME="$WORK/home" TMPDIR="${TMPDIR:-/tmp}" LANG=en_US.UTF-8 USER="${USER:-}" \
  GTM_PG_DIR="${GTM_PG_DIR:-}" GTM_MIGRATIONS_DIR="${GTM_MIGRATIONS_DIR:-}" \
  GTM_KEYCHAIN=off GTM_TELEMETRY=off GTM_DESKTOP_DATA="$DATA" GTM_WALK_PAIR="$(openssl rand -hex 16)" \
  "$EXE" "--data=$DATA" >"$LOG" 2>&1 &
PID=$!
ready=0; seen=0
for _ in $(seq 1 $((WAIT * 2))); do
  w=$(windows "$PID"); [ "${w:-0}" -gt "$seen" ] && seen=$w
  grep -q "gtm desktop: app on http://127.0.0.1:" "$LOG" && { ready=1; break; }
  kill -0 "$PID" 2>/dev/null || break
  sleep 0.5
done
[ $ready = 1 ] || fail "the server's ready line never came in ${WAIT}s"
# After the ready line the backup code is handled and the window would have been shown: watch a while longer.
for i in $(seq 1 20); do
  w=$(windows "$PID"); [ "${w:-0}" -gt "$seen" ] && seen=$w
  [ -s "$DATA/backup-code.txt" ] && [ "$i" -ge 10 ] && break
  sleep 0.5
done
# 
[ "$seen" = 0 ] || fail "the walk build put $seen window(s) or dialog(s) on the screen"
[ -s "$DATA/backup-code.txt" ] || fail "no backup-code.txt in the data folder"
mode=$(stat -f %Lp "$DATA/backup-code.txt")
[ "$mode" = 600 ] || fail "backup-code.txt is readable by others (mode $mode)"
echo "ok no window or dialog on screen, backup code in backup-code.txt (mode 600)"

# 
if [ "$IDLE" -gt 0 ]; then
  sleep 20
  first=$(wc -l <"$STARTS" | tr -d ' ')
  echo "first round started $first CLI processes; idling ${IDLE}s"
  sleep "$IDLE"
  total=$(wc -l <"$STARTS" | tr -d ' ')
  extra=$((total - first))
  if [ "$first" -gt 0 ] && [ "$extra" -le "$first" ]; then
    echo "ok $extra more CLI starts in ${IDLE}s idle (at most one round of $first)"
  elif [ -n "${STRICT_IDLE:-}" ]; then
    fail "$extra more CLI starts in ${IDLE}s idle (one round is $first)"
  else
    echo "KNOWN FAILING (open, main.rs:1196): $extra more CLI starts in ${IDLE}s idle (one round is $first)"
  fi
fi
cleanup
echo "PASSED"
