# Developer guide

## How it's built

One Rust program serves the app, runs background jobs and keeps the data in a Postgres database. The screens are React,
built into the program. The Mac app (Tauri) wraps it and starts its own Postgres, so people install nothing else.

| Folder | What's in it |
|---|---|
| `crates/` | The server, background jobs, agents' tools, data lookups and connections |
| `web/` | The screens |
| `desktop/` | The Mac app |
| `migrations/` | Database changes: numbered files, applied once each. Never edit one that has shipped |
| `tools/` | Test helpers, including a stand-in for the AI, and release scripts |
| `docs/` | [Self-hosting](./self-hosting.md) and [testing](./testing.md) |

**Writing** runs on the person's own Claude Code or Codex sign-in, or their own AI key. **Data** (search results,
keywords, people, companies, ads) comes from providers they choose, on their own keys.

## Run it from source

You need Rust (the version in `rust-toolchain.toml`) and Node 22.

```bash
cd web && npm ci && npm run build && cd ..   # the screens
cargo xtask dev                              # Postgres and server → http://localhost:3300
```

Builds from source send no usage counts.

## Test it

```bash
cargo nextest run --workspace                # the app (each test in its own process)
cd web && npm run build                      # types, translations and the screens
```

The browser tests and everything else are in [testing.md](./testing.md).
