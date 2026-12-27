#!/bin/sh
# Builds the backup tools (pg_dump, pg_restore, pg_dumpall) from the PostgreSQL source of the same version as the
# bundled server and puts them in desktop/src-tauri/postgres/bin next to it. The embedded-postgres package ships only
# initdb, pg_ctl and postgres. The tools load the bundled libpq (lib/libpq.5.dylib, same version); nothing outside the
# app is used, and the app never runs a pg_dump found on the PATH (src/pgtools.rs).
# Run after prepare-postgres.sh. Mac only for now (Windows builds go without; the app then skips the portable copy).
# Usage: sh desktop/build-pg-tools.sh [work folder]
set -eu
VER=18.4
SHA256=81a81ec695fb0c7901407defaa1d2f7973617154cf27ba74e3a7ab8e64436094
HERE=$(cd "$(dirname "$0")" && pwd)
OUT="$HERE/src-tauri/postgres"
die() { echo "build-pg-tools: $*" >&2; exit 1; }
[ "$(uname)" = Darwin ] || { echo "build-pg-tools: not a Mac, skipped"; exit 0; }
[ -x "$OUT/bin/postgres" ] || die "run prepare-postgres.sh first"
[ -f "$OUT/lib/libpq.5.dylib" ] || die "the bundled libpq is missing ($OUT/lib/libpq.5.dylib)"
have=$("$OUT/bin/postgres" --version | awk '{print $3}')
[ "$have" = "$VER" ] || die "the bundled server is $have; this script builds $VER (update VER and SHA256)"
WORK=${1:-$(mktemp -d)}
mkdir -p "$WORK" && cd "$WORK"
TAR="postgresql-$VER.tar.bz2"
[ -f "$TAR" ] || curl -fsSLO "https://ftp.postgresql.org/pub/source/v$VER/$TAR"
echo "$SHA256  $TAR" | shasum -a 256 -c - >/dev/null || die "checksum mismatch for $TAR"
rm -rf "postgresql-$VER" inst && tar -xjf "$TAR"
cd "postgresql-$VER"
export MACOSX_DEPLOYMENT_TARGET=12.0
# Client tools only: no ICU, readline or OpenSSL (they talk to the app's own database on 127.0.0.1); zlib from macOS.
./configure --prefix="$WORK/inst" --without-icu --without-readline --without-openssl --with-zlib >"$WORK/configure.log" 2>&1 \
  || die "configure failed (see $WORK/configure.log)"
{
  make -C src/backend generated-headers
  for d in src/common src/port src/fe_utils src/interfaces/libpq; do make -j4 -C "$d"; done
  make -j4 -C src/bin/pg_dump install
} >"$WORK/make.log" 2>&1 || die "build failed (see $WORK/make.log)"
for t in pg_dump pg_restore pg_dumpall; do
  cp "$WORK/inst/bin/$t" "$OUT/bin/$t"
  chmod 755 "$OUT/bin/$t"
  install_name_tool -change "$WORK/inst/lib/libpq.5.dylib" "@loader_path/../lib/libpq.5.dylib" "$OUT/bin/$t" 2>/dev/null
  # Only the app's own folder or the system: nothing from the build machine.
  if otool -L "$OUT/bin/$t" | tail -n +2 | awk '{print $1}' | grep -vE '^(@loader_path/\.\./lib/|/usr/lib/|/System/)' | grep -q .; then
    die "$t still loads a library from outside the app"
  fi
  codesign -s - -f "$OUT/bin/$t" 2>/dev/null # re-sealed after the change (release signing replaces this)
  "$OUT/bin/$t" --version >/dev/null || die "$t doesn't run"
done
echo "build-pg-tools: $("$OUT/bin/pg_dump" --version) in $OUT/bin"
