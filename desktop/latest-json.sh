#!/bin/sh
# Writes latest.json, the feed the desktop app checks for updates (stage 7.3g), after a signed build:
#   TAURI_SIGNING_PRIVATE_KEY=… TAURI_SIGNING_PRIVATE_KEY_PASSWORD=… tauri build --config '{"bundle":{"createUpdaterArtifacts":true}}'
#   desktop/latest-json.sh <version> <base url where the .tar.gz will sit> [notes]
# Upload "GTM Engineers.app.tar.gz" and latest.json to that address (R2); tauri.conf.json plugins.updater.endpoints
# points at latest.json. Apple Silicon only (Intel Macs aren't supported); the release workflow writes the full feed with Windows.
set -eu
version="$1"; base="${2%/}"; notes="${3:-}"
dir="${CARGO_TARGET_DIR:-$(dirname "$0")/src-tauri/target}/release/bundle/macos"
sig="$dir/GTM Engineers.app.tar.gz.sig"
[ -f "$sig" ] || { echo "no $sig: build with createUpdaterArtifacts and the signing key set" >&2; exit 1; }
VERSION="$version" BASE="$base" NOTES="$notes" SIG="$sig" OUT="$dir/latest.json" python3 -I -c '
import json, os, datetime
sig = open(os.environ["SIG"]).read().strip()
feed = {"version": os.environ["VERSION"], "notes": os.environ["NOTES"],
        "pub_date": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "platforms": {"darwin-aarch64": {"signature": sig, "url": os.environ["BASE"] + "/GTM%20Engineers.app.tar.gz"}}}
json.dump(feed, open(os.environ["OUT"], "w"), indent=2)
print(os.environ["OUT"])'
