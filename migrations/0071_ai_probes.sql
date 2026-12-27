-- 0063_ai_probes.sql: what this changes and why (one line).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.

-- 0063_ai_probes.sql: "Ask the AIs" — one question asked once on each AI the customer picks; kept 7 days so asking again reuses it.
create table if not exists ai_probes (
  id uuid primary key default gen_random_uuid(),
  company_id text not null,
  question text not null,
  qkey text not null,                              -- lowercased, spaces squeezed: same question = same key
  market text not null default '',
  engine text not null,                            -- ChatGPT | Gemini | AI Overview | Claude | Perplexity
  result jsonb not null,                           -- text, brands, you_at, cited, sources, searches
  cost_usd numeric not null default 0,
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists ai_probes_lookup on ai_probes (company_id, qkey, engine, created_at desc);
create index if not exists ai_probes_recent on ai_probes (company_id, created_at desc);
