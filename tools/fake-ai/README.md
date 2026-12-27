# Fake AI (tests only)

A stand-in for the person's own AI. It never calls a model and costs nothing. It has two faces:

- **The CLIs**: `claude` and `codex` shims that answer like Claude Code and Codex (`--version`, `auth status --json`,
  `login status`, `debug models`, `claude -p … --output-format stream-json|json|text`, `codex exec --json … -o file`).
- **An OpenAI-style API** (`serve`): what the server writes with (`AI_BASE_URL`), as the Mac app's AI bridge is.

## Use it

```sh
node tools/fake-ai/fake-ai.mjs install /tmp/fake-bin --home /tmp/fake-state   # writes claude + codex
PATH=/tmp/fake-bin:$PATH  <the app>        # the app finds a CLI on PATH first (desktop/src-tauri/src/ai.rs `candidates`)
GTM_DESKTOP_AI_ENGINE=claude               # optional: only that engine
node tools/fake-ai/fake-ai.mjs serve --port 0 --home /tmp/fake-state --bin /tmp/fake-bin   # the API; prints its address
```

The Mac app runs CLIs with a cleared environment, so the shims carry their state folder (`--home`) inside them.
In that folder: `control.json` (the fault), `calls.jsonl` (every call: arguments, prompt, answer, tool results),
`sessions/` (for `--resume`), `script.json` (recorded answers).

## Recorded answers

`script.json` (or `POST /__script`):

```json
{ "answers": [ { "match": "capital of atlantis", "text": "Poseidonia.",
                 "tools": [ { "name": "company", "args": {} },
                            { "name": "send_email", "args": { "to": "$keywords" }, "approve": true } ] } ],
  "default": "Fake answer {n}: I heard \"{ask}\"." }
```

`match` is a regular expression on what the person said last. `{n}` counts answers, `{turn}` is the turn in a resumed
session, `$ask` / `$keywords` fill tool arguments.

## Our tools over MCP (the desktop chat, 24 Dec)

Given `--mcp-config <file or JSON>` (stdio or http servers), the fake Claude Code connects, lists the tools
(`system/init` shows them as `mcp__<server>__<tool>`), then calls the rule's `tools` in order, emitting `tool_use` and
`tool_result` events. A step with `"approve": true` first calls the `--permission-prompt-tool` (Claude Code's
`{tool_name, input}` → `{"behavior": "allow" | "deny", "message"}`); a deny becomes an error tool result. Text streams
as `stream_event` `text_delta`s with `--include-partial-messages`, then `assistant` and `result` (with `session_id`;
`structured_output` with `--json-schema`). `--resume <id>` continues a saved session; an unknown id fails like the real
CLI ("No conversation found with session ID").

**It refuses unsafe arguments** (exit 3, logged): built-in tools left on (no `--tools ""`), `--allowedTools` naming
anything but `mcp__gtm__*`, `--mcp-config` without `--strict-mcp-config`, `--dangerously-skip-permissions`, a bypass
permission mode, `--add-dir`. So any walk through the real app fails loudly if the app ever gives Claude Code its own
tools. Check a command line yourself: `node fake-ai.mjs check-args -- -p --tools "" …`.

## Faults

```sh
node tools/fake-ai/fake-ai.mjs fault <name> [--times N] [--delay MS] --home /tmp/fake-state     # "none" turns it off
curl -X POST <api>/__fault -d '{"fault":"slow","times":1,"delayMs":8000}'
```

| Fault | CLI | API |
|---|---|---|
| `slow` | streams the answer over `--delay` ms (default 20 s) | answers after `--delay` |
| `silent` | starts (init event), then says nothing | never answers |
| `cut` | dies (SIGKILL) halfway through the answer | closes the connection mid-body / mid-stream |
| `exit` | exits 1 with an error on stderr, no result | 500 |
| `limit` | `is_error` result "Claude AI usage limit reached\|<time>", exit 1 | 429 "usage limit reached" |
| `signedout` | `auth status` says signed out; asks fail "Please run /login" | 401 |
| `error_success` | `result` with `subtype: "success"` **and** `is_error: true`, exit 0 | 200 with an empty answer |
| `malformed` | broken JSON lines, no result, exit 0 | 200 with broken JSON |
| `retry` | one `api_retry` event, then a normal answer | answers after 0.5 s |

`--times N` uses the fault for N calls, then it's off. API extras: `GET /__calls`, `POST /__reset`,
`GET /__ai/list` (what the Mac app's AI list would show, asked of the installed shims as the app asks them).

Its own checks: `node --test tools/fake-ai/test.mjs`.
