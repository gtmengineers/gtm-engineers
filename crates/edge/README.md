# gtm-pages (Rust): personalised pages on customers' subdomains, served by Cloudflare

The app writes each live page's HTML to R2 (`lp-sites/<host>/<slug>/…`). This Worker serves it on `go.theirsite.com`
without the app in the path. Forms are the only thing sent on to the app.

Below, `your-domain.example` is a zone you own on Cloudflare and `app.your-domain.example` is where the app runs.

## One-time setup on Cloudflare (your zone)
1. **SSL/TLS → Custom Hostnames**: enable Cloudflare for SaaS.
2. **DNS**: add `pages` → AAAA `100::`, **Proxied**. It is a placeholder origin; the Worker answers.
3. **Custom Hostnames → Fallback Origin**: `pages.your-domain.example`.
4. **Workers Routes** on the zone:
   - `*/*` → `gtm-pages`
   - `app.your-domain.example/*` → *None*
   - `your-domain.example/*` → *None*
   - `www.your-domain.example/*` → *None*
   - any other host on the zone → *None*
5. In `wrangler.jsonc`, set the vars and the bucket:
   - `APP_ORIGIN`: the app's address, e.g. `https://app.your-domain.example`
   - `OWN_ZONE`: your zone, e.g. `your-domain.example` (its own hosts are never served by the Worker)
   - `PAGES_HOST`: `pages.your-domain.example`
   - `r2_buckets[0].bucket_name`: the same bucket as the app's `R2_BUCKET`
6. Deploy: `cd crates/edge && npx wrangler deploy` (wrangler 4.172 or later; its build step installs `worker-build` and compiles to wasm), then `npx wrangler secret put LP_EDGE_KEY` (a long random
   string, e.g. `openssl rand -hex 32`).

## The app's environment
- `LP_EDGE=cloudflare`
- `LP_EDGE_KEY`: the same value as the Worker's secret
- `LP_CNAME_TARGET=pages.your-domain.example`
- `CLOUDFLARE_API_TOKEN`: your zone, permission SSL and Certificates: Edit
- `CLOUDFLARE_ZONE_ID`

## What a customer does
Adds one record at their DNS: `go` CNAME `pages.your-domain.example`, then presses **Check again** in Pages › Publish.
Cloudflare issues the HTTPS certificate, usually within minutes.

## Sitemaps, moved pages and pages at a path
- The app also writes `lp-sites/<host>/sitemap.xml` and `robots.txt`; the Worker serves them at `/sitemap.xml` and `/robots.txt`.
- A renamed page's old address has a `routes.json` of `{ "v": 1, "moved": "/<new slug>" }`: the Worker answers 301.
- **Pages at a path on the customer's own site** (`theirsite.com/resources/<slug>`): their site sends `/resources/*` to
  `https://pages.your-domain.example/lp-site/<their host>/*` (Vercel rewrite, Netlify 200 rule, Nginx `proxy_pass`, or a
  Worker on their zone; the app shows the exact snippet). `PAGES_HOST` is that host: requests for `/lp-site/…` on it are
  served here instead of passing to the origin. `routes.json` carries `prefix`, so forms and redirects answer on their
  path. `/lp-site/<host>/_lp/ping` answers `lp-ok <host>` (the app's set-up check).
- Nothing more to change on the zone: `pages.your-domain.example/*` already reaches the Worker through the `*/*` route.

## Rust build and check
- `cargo test` in `crates/edge` runs the routing tests on this computer; `worker-build --release` makes `build/` (wasm
  ~640 KB, ~220 KB compressed).
- `contracts/edge/run.sh` runs the TypeScript Worker and this one side by side under `wrangler dev --local` (offline)
  with the same pages: every answer and every form sent to the app must match.
