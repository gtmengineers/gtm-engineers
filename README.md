# GTM Engineers

AI agents that do a B2B company's go-to-market work, with a person approving what goes out. Open source (AGPL-3.0),
runs on your computer, works with your own AI and your own tools.

| Agent | What it does |
|---|---|
| **Search** | Keyword research, content plans, briefs, drafts with a live content score, AI-answer (AEO) visibility, rank tracking |
| **Outbound** | Lead lists with enrichment, plays, sequences sent through your Instantly or Smartlead |
| **ABM** | Target accounts, intent signals, personalised landing pages, LinkedIn ads |
| **Social** | LinkedIn and X posts from your sources, scheduled and published |
| **Newsletter** | Issues planned from your content and sent through your tool |
| **Ads** | Google, Meta and LinkedIn campaigns: daily keyword, bid and budget suggestions you approve |
| **Creatives** | Ads, images and videos from your brand |
| **PR** | Journalist and guest-post outreach |
| **Chief** | Your morning brief, follow-ups and suggestions across the agents, from your own data |

Two human reviews by default: the plan (what gets made) and each draft. Nothing paid runs without a yes.

## Download

Mac (Apple Silicon): the latest `.dmg` from [Releases](../../releases/latest). Signed and notarised; it updates itself.
Each release lists SHA-256 checksums, a parts list (SBOM) and GitHub's build record:
`gh attestation verify <file> -R <this repo>`.

## How it runs

- One Rust program serves the app, runs background jobs and keeps your data in a Postgres database it starts itself.
  The Mac app wraps it; nothing needs installing.
- **Writing** runs on your own Claude Code or Codex sign-in, or your own AI key.
- **Data** (search results, keywords, company and people data, ad libraries) comes from providers you choose, on your
  own keys: Settings › Where data comes from.
- **Your tools** (Search Console, HubSpot, LinkedIn, Slack, Instantly…) connect with your own accounts; any MCP server
  can be added in Settings › Connections.
- **Usage counts:** official downloads send anonymous counts (app version, system, how often each part of the app is
  used, never names, text, keys or addresses). Off in the menu (Share anonymous usage) or with `DO_NOT_TRACK=1`.
  Builds from source send nothing.

## Build from source

Needs Rust (see `rust-toolchain.toml`) and Node 22.

```bash
cd web && npm ci && npm run build && cd ..   # the screens, built into the program
cargo xtask dev                              # Postgres + server → http://localhost:3300
cargo test --workspace
```

The Mac app: `desktop/` (Tauri). Run your own server for a team: [docs/self-hosting.md](docs/self-hosting.md).

Database changes are new numbered files in `migrations/`, applied once each; never edit one that has shipped.

## Security

Report a vulnerability privately: see [SECURITY.md](SECURITY.md).

## Licence

[AGPL-3.0](LICENSE). If you run a modified version for other people over a network, you must offer them its source.
It covers this project's own code and content. Pictures, video, fonts, logos and the texts in the ad library
(`data/ad-library-linkedin.json`) belong to others and keep their own terms: [CREDITS.md](CREDITS.md).
