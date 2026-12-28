# Self-hosting

Everything is configured with environment variables; `.env.example` lists every one with a short note. This page is
the order to set them up in.

## 1. What you run

One program, `gtm-server`, in one image (`Dockerfile`, about 60 MB):

| Piece | Command | Notes |
|---|---|---|
| Web app | `/app/gtm-server` | API, screens and MCP on `PORT` (3300 in the image). Health: `/api/health`. |
| Worker | `/app/gtm-server worker` | Background jobs and schedules. Run at least one. Stops cleanly on SIGTERM. |
| Migrations | `/app/gtm-server migrate` | Before each release. Applies new files in `migrations/` once, then makes `OWNER_EMAILS` owners of the first company. |

Sign-in settings are built into the screens: pass `NEXT_PUBLIC_SUPABASE_URL`, `NEXT_PUBLIC_SUPABASE_ANON_KEY` (and
`NEXT_PUBLIC_AUTH_GOOGLE=on` for Google sign-in) as build args, and set the same variables at run time.

### On one computer: Docker Compose

```bash
cp .env.example .env        # fill in APP_URL, OWNER_EMAILS, the four secrets, then AI, data and sign-in
docker compose up -d        # Postgres, migrations, app and worker → http://localhost:3300
```

Upgrades: `git pull && docker compose up -d --build` (migrations run first, every start).

### Anywhere else

Any host that runs a container: the app with `HOST=0.0.0.0` (set in the image), the worker as a second container from
the same image, and `migrate` before each release.

## 2. Required

1. **Postgres** → `DATABASE_URL`. Any host works (Supabase, Neon, RDS, your own).
2. **App address** → `APP_URL`. Every OAuth redirect URI is derived from it.
3. **AI** → `AI_API_KEY`, `AI_MODEL`, optionally `AI_BASE_URL` (default OpenRouter). Any OpenAI-compatible Chat
   Completions API. The model must support tool calls; picture checks need one that reads images.
4. **Data** → `TREG_TOKEN`. Search, keyword, company, people, ad and social data. Costs are logged per run and shown
   in Settings › Usage.
5. **Sign-in** → a Supabase project's `NEXT_PUBLIC_SUPABASE_URL`, `NEXT_PUBLIC_SUPABASE_ANON_KEY` and
   `SUPABASE_SERVICE_ROLE_KEY`. Set `OWNER_EMAILS` (and optionally `COMPANY_NAME`): `migrate` makes those people
   owners of the first company. They invite everyone else from Settings › Team.
6. **Files** → a Cloudflare R2 bucket: `R2_ACCOUNT_ID`, `R2_ACCESS_KEY_ID`, `R2_SECRET_ACCESS_KEY`, `R2_BUCKET`.
   Required in production; otherwise files go to `UPLOADS_DIR` (`/data/uploads` in the image, a volume).
7. **Secrets** → `ABM_SECRET_KEY`, `ABM_TAG_SECRET`, `GEN_KEYS_SECRET`, `SHARED_SALT`: each `openssl rand -hex 32`.
   Never change them after data is stored with them.

## 3. Optional, per feature

| Feature | Set up |
|---|---|
| Customers' tools (Search Console, Analytics, HubSpot, Slack, LinkedIn posting, …) | See "Customer tool connections" in `.env.example`. |
| Sending outbound email | Nothing on the server: each company adds its own Instantly API key in Outbound › Settings. Smartlead isn't supported for sending yet. |
| Google Ads | Your own Google Cloud OAuth client and Ads developer token (`GOOGLE_ADS_*`). Redirect URI `<APP_URL>/api/connections/google-ads/callback`. |
| LinkedIn Ads (ABM) | Your own LinkedIn app with the Advertising API (`LINKEDIN_*`). Redirect URI `<APP_URL>/api/abm/linkedin/callback`. |
| X bookmarks import | Your own X app, OAuth 2.0 with PKCE (`X_*`). |
| Email the app sends (reports, alerts) | `RESEND_API_KEY`, `EMAIL_FROM`. |
| PR press desk mailboxes | Your own OpenMail account (`OPENMAIL_*`). |
| Landing pages on customers' subdomains | A Cloudflare zone and the Worker in `crates/edge/` (see its README), then `LP_EDGE=cloudflare`, `LP_EDGE_KEY`, `LP_CNAME_TARGET`, `CLOUDFLARE_*`. Without it, pages are served by the app. |
| Website visitor tag | `gtm-template/` holds a Google Tag Manager template; set its App address field to your `APP_URL`. |
| `gtme` command line | `cargo build --release -p gtm-cli`, then `gtme login --app <APP_URL>`. |

## 4. Upgrades

Pull the new version, run `migrate`, then restart the app and the worker. Migrations are numbered and applied once;
a file that was already applied is never edited (a fix goes in a new file).
