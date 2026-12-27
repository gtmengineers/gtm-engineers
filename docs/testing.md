# Testing: what runs when

The checks that catch bugs before customers do. Three layers: every change (automatic, free), every release
(automatic, on a Mac), and before tagging a release (by hand, on the owner's own Claude).

No check ever calls a paid model or needs a key, except the two by-hand ones at the end, which run on the owner's own
Claude plan.

## On every change (GitHub, Linux) — `.github/workflows/ci.yml`

| Check | What it proves | Run it here |
|---|---|---|
| Rust: format, lint, `cargo test --workspace` | The ~600 unit and database tests. A database test **fails** if its Postgres can't start; it is never quietly skipped | `PG_BIN=<postgres bin> cargo test --workspace` |
| Desktop tests | The Mac app's AI bridge; the chat's Claude Code is never given its own tools (Bash, Read, Edit, Write, WebFetch …) and never skips permissions | `cargo test --manifest-path desktop/src-tauri/Cargo.toml` |
| Web checks | Types, timers, live ids, translations, the build | `cd web && npm run build` |
| Fake AI checks | The stand-in for Claude Code / Codex behaves like them, faults included | `node --test tools/fake-ai/test.mjs` |
| Screen walks, WebKit + Chromium | A new customer from the front door: first run (name, AI found, website read, profile), a chat question and its answer, reload, server restart, then every screen opens with no browser error, no "This page didn't open", no blank page | `cd web && npm run check:walk` |
| Fault walks | The app killed mid-answer and restarted, a double click on Send, the network dropping mid-answer | `cd web && npm run check:faults` |
| Long-chat memory (deterministic) | A 5,000-message chat: each planted fact reaches the AI when asked about; opening the chat takes under 900 ms | `node tools/memory-test/run.mjs` |

The walks and the memory test start the built server on a fresh, empty data folder and a fresh Postgres, set up like
the Mac app (`web/e2e/stack.mjs`), with the **fake AI** answering (`tools/fake-ai`, see its README). They need:

```sh
cargo build -p gtm-server                       # the server (or set GTM_SERVER_BIN=<path>)
cd web && npm ci && npx playwright install webkit chromium   # once
export PG_BIN=<Postgres bin folder>             # e.g. the embedded one: …/@embedded-postgres/darwin-arm64/native/bin
```

### Known failures

Some checks fail today because a fix is still being built in another branch. They're listed with a TODO in
`web/e2e/known-failing.json` (walks) and `tools/memory-test/known-failing.json` (memory). A listed check that fails
is reported as **KNOWN FAILING** and doesn't stop the run; when it starts passing the run says **NOW PASSING**: delete
its line with the fix and from then on it's a hard gate. Anything not listed fails the run.

On 24 Dec these were listed: the chat disappearing on reload and on restart, the answer after a crash, and the
memory checks (old facts don't reach the AI; no screen opens a chat by id yet).

### Test databases never leak

`TempPg` (Rust) and `stack.mjs` (walks) put each database in a `gtm-testpg-<pid>-<port>` temp folder with a watchdog
that stops it when the test process ends, however it ends (panic, Ctrl-C, kill, crash). The first database a test run
starts also stops leftovers from dead runs. Database tests only skip with `GTM_TEST_SKIP_DB=1`, and then each one
prints `SKIPPED, NOT RUN` (never counted as passed).

## On every release (GitHub, Mac) — `.github/workflows/release.yml`

Before anything is signed, notarised or uploaded, an unsigned build of the same `.app` is launched on an empty data
folder (`tools/smoke/packaged-app.sh`): it must print the server's ready line, load the app in its window, quit through
its normal exit (server, worker and database stopped) and leave no crash report in `~/Library/Logs/DiagnosticReports`.
If it fails, the release stops. This is what catches a missing macOS permission or a missing file in the bundle.

Run it here on any built app (never on your own data: it always uses a new temp folder and `GTM_KEYCHAIN=off`):

```sh
tools/smoke/packaged-app.sh "desktop/src-tauri/target/aarch64-apple-darwin/release/bundle/macos/GTM Engineers.app"
# a debug binary: GTM_PG_DIR=<postgres folder> GTM_MIGRATIONS_DIR=$PWD/migrations tools/smoke/packaged-app.sh <path>/gtm-desktop
```

## Before tagging a release (by hand, on the owner's Claude)

A missing run means no release. Both use the owner's own Claude plan (no other cost) and take about an hour together.

1. Start a test build of the Mac app on its own data folder with a pairing code you choose:
   `GTM_DESKTOP_DATA=/tmp/gtm-walk GTM_WALK_PAIR=<16+ characters> <debug build>/gtm-desktop`
2. **The 40-ask chat walk**, 3 tries each:
   `python3 tools/chat-walk/walk.py /tmp/gtm-walk <code> --site <your site>`
   Each answer is scored by code checks in `tools/chat-walk/asks.json`; add `--judge` for a pass/fail judgment on the
   rest. The **regression asks** (the 8 failures found on 24 Dec, marked `regression`) must pass every try (pass^3);
   the run exits 1 if one doesn't. Rescore saved answers after changing checks: `walk.py --rescore results.json`.
3. **The long-chat memory test with real answers**, 3 tries per question:
   `node tools/memory-test/run.mjs --real /tmp/gtm-walk <code>`
   Recall at messages 10, 500, 2,500 and 4,900; a fact that changed later (the newer one must win); a dated event;
   and a question nothing in the chat answers (it must say it doesn't know). Results in
   `tools/memory-test/results-real.json`.
4. Keep both results files with the release notes.
