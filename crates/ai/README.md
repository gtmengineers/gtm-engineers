# AI foundation

Behavior sources (read-only, still used by the Node fallback):

- `.oss-ref/pipeline/ai/chat.ts`: config/status, OpenRouter default, Chat Completions JSON, tools, images, fast model selection, result parsing, timeout and retry errors.
- `.oss-ref/pipeline/agent/cli.ts`: writing doorway; API calls and null session ID.
- `.oss-ref/pipeline/engine/ai.ts`: Jev judgment/choice preparation and parsing, research, deterministic table writing and copy checks.
- `.oss-ref/pipeline/engine/providers/mock.ts`: first SHA-256 word used by mock judgments/research.

This frozen version has no Anthropic Messages HTTP client, no writer SSE implementation, and no Claude Code/Codex process hand-off. The `cli.ts` name is historical: its current implementation calls the server's OpenAI-compatible API. No subprocess or alternate protocol is invented here. `Client::stream` extends the existing Chat Completions transport with an incremental futures Stream of text deltas; it does not buffer the response body. Writer usage metadata is retained separately in `Reply`, without changing Node's `ChatResult` fields or inventing a token price.

`Config::from_lookup` accepts the central config's lookup function. Keys are never loaded from files or HOME, and Config does not implement Debug. The same reqwest client and retry/timeout path serve chat, complete, vision and streaming. Retries are three attempts with 2s/4s delays, only for network failures, 429 or 5xx; 400 and refused keys fail immediately. Redirects are disabled so a request cannot forward a customer's key to another host.

Managed Jev/research operations accept a transport callback from the provider layer, keeping accounting outside the AI logic without adding a crate dependency or a second transport. Request builders expose the endpoint, body, workspace and idempotency key. `Context` is an ordered list of key/value pairs because Node's mock hash and Jev evidence depend on insertion order. Supply fields in the original JSON document's order; do not reconstruct them from a sorted map. Responses take the provider's cost unchanged.

Safety corrections required by this task: `PROVIDER_MODE=mock` blocks all direct model HTTP, and table writing/judgment/research return Node's local mocks when no key is supplied. Low-level chat with no key keeps Node's WriterNotConnected message. Direct chat/cliTurn in explicit mock mode fail locally because Node supplies no generic mock chat reply (its table caller handles the mock first).

Regenerate golden fixtures from the repository root:

```sh
mkdir -p .dev/codex-home
env -i PATH="$PATH" HOME="$PWD/.dev/codex-home" node crates/ai/tests/golden/gen.mjs
cargo test --offline -p gtm-ai
cargo clippy --offline -p gtm-ai --all-targets -- -D warnings
cargo fmt --all --check
```

The generator transpiles the actual OSS source in memory, permits only explicit stub imports, captures fake-fetch bodies, and never invokes the real managed provider, sign-in code or CLI. Fixtures are under this crate, not the protected capture/record contracts. Wiremock uses disposable loopback ports; no app or soak process is started or stopped. The current agent sandbox denies local port binding, so the wiremock tests must be run in an environment allowing 127.0.0.1 listeners before considering the step's gate complete.
