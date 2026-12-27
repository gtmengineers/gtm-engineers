---
name: build-a-list
description: Build a list of target companies in GTM Engineers from a short description of who to sell to (industry, size, countries, buyer titles). Use when the person asks for a list of accounts, companies to target, a TAM list or "find me companies like…".
---

# Build a list

Uses the `gtm-engineers` tools. If they aren't available, tell the person to run `/mcp` and sign in to gtm-engineers.

1. **Ask only what's missing** (one short question at most): what they sell, the industry, company size (employees), countries, and the job titles they sell to. Use what they already said.
2. `create_table` with a plain name, e.g. "Fintech CFOs · US · 50–500".
3. `set_brief` on that table with offer, industry, employees_min/max, countries, personas and any signals or exclusions they gave. Later columns read this brief.
4. `search_companies` with 2–5 keywords, the countries and the size range. Start with `limit` 25.
5. `query_rows` (limit 10) and show the person the first rows as a short table: company, domain, size, country.
6. Ask: keep going (another `search_companies` with different keywords, up to 100 per call), or enrich these (use the **enrich-a-list** skill).

Rules
- Searching uses paid data. Say roughly how many rows you'll add before a big search (over 100).
- Never invent companies or fill cells yourself; only the tools add rows.
- Finish by naming the table so they can open it in the app (Outbound → Tables).
