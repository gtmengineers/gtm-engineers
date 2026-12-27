#!/bin/sh
# Copies Postgres (bin/ lib/ share/) into desktop/src-tauri/postgres/ for the app bundle (stage 7.3c). The source is the
# embedded-postgres package for this platform (npm `@embedded-postgres/<platform>`, its native/ folder). Symlinks are
# turned into real files under the names the programs load (a bundle copy could follow them and store a library twice);
# names nothing loads are dropped. Usage: sh desktop/prepare-postgres.sh /path/to/native
set -eu
SRC=${1:?the embedded-postgres native/ folder}
HERE=$(cd "$(dirname "$0")" && pwd)
OUT="$HERE/src-tauri/postgres"
# An unpacked `npm pack` tarball has no links (npm makes them at install from native/pg-symlinks.json): make them here,
# or the programs can't find libraries such as libzstd.1.dylib.
if [ -f "$SRC/pg-symlinks.json" ] && [ -f "$SRC/../scripts/hydrate-symlinks.js" ]; then
  (cd "$SRC/.." && node scripts/hydrate-symlinks.js)
fi
rm -rf "$OUT" && mkdir -p "$OUT"
cp -R "$SRC/bin" "$SRC/lib" "$SRC/share" "$OUT/"
# Not needed to run: headers, build files, static libraries.
rm -rf "$OUT/include" "$OUT/lib/pkgconfig" "$OUT/lib/postgresql/pgxs" 2>/dev/null || true
find "$OUT/lib" -name '*.a' -delete
if [ "$(uname)" = Darwin ]; then
  refs=$(for f in "$OUT"/bin/* "$OUT"/lib/*.dylib "$OUT"/lib/postgresql/*.dylib; do
    [ -L "$f" ] && continue
    otool -L "$f" 2>/dev/null | tail -n +2 | awk '{print $1}' | grep -E '^@(loader|rpath|executable)' | sed 's|.*/||'
  done | sort -u)
  for link in $(find "$OUT/lib" -maxdepth 1 -type l); do
    name=$(basename "$link")
    if echo "$refs" | grep -qx "$name"; then cp -L "$link" "$link.tmp" && rm "$link" && mv "$link.tmp" "$link"; else rm "$link"; fi
  done
  for f in "$OUT"/lib/*.dylib; do
    echo "$refs" | grep -qx "$(basename "$f")" || rm "$f"
  done
fi
du -sh "$OUT"
