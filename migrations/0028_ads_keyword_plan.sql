-- 0028_ads_keyword_plan.sql: the Ads agent's Google Ads keyword plan. Market keyword data in the warehouse
-- (shared, public, stored once) and each company's plans and judgments (its own rows).
-- Keys: keyword_norm = NFKC, lowercase, single spaces, trimmed; location_code / language_code as Google uses them
-- (2840 / 'en' = United States, English). Facts are append-only by month: a later month adds rows, never overwrites.

-- One keyword in one place and language.
create table if not exists wh.dim_keyword (
  keyword_norm text not null,
  location_code integer not null,
  language_code text not null,
  keyword_text text not null,
  first_seen_at timestamptz not null default now(),
  _loaded_at timestamptz not null default now(),
  primary key (keyword_norm, location_code, language_code)
);

-- One keyword x month x source: Google's numbers for it that month.
create table if not exists wh.fct_keyword_month (
  keyword_norm text not null,
  location_code integer not null,
  language_code text not null,
  month date not null,
  source text not null,                         -- google_ads_planner | keyword_data | competitor_ads
  volume integer,
  cpc_low_usd numeric(12,4),
  cpc_high_usd numeric(12,4),
  competition text,
  competition_index integer,
  _call_id text,
  _loaded_at timestamptz not null default now(),
  primary key (keyword_norm, location_code, language_code, month, source)
);

-- One domain x keyword x month x paid/organic: an advertiser bidding on (or ranking for) a keyword.
create table if not exists wh.fct_advertiser_keyword_month (
  domain text not null,
  keyword_norm text not null,
  location_code integer not null,
  language_code text not null,
  month date not null,
  kind text not null check (kind in ('paid', 'organic')),
  source text not null,
  est_cpc_usd numeric(12,4),
  est_monthly_cost_usd numeric(12,4),
  position integer,
  _call_id text,
  _loaded_at timestamptz not null default now(),
  primary key (domain, keyword_norm, location_code, language_code, month, kind, source)
);
create index if not exists fct_advertiser_keyword_month_kw on wh.fct_advertiser_keyword_month (keyword_norm, location_code, language_code, month);

-- One company x keyword x judging run: is it for this company's ICP, and how close to buying (workspace data).
create table if not exists wh.fct_keyword_judgment (
  company_id text not null,
  keyword_norm text not null,
  location_code integer not null,
  language_code text not null,
  run_id uuid not null,
  icp_prob numeric(5,4),
  rung text,                                    -- brand | high_intent | competitor | problem | research | junk
  model text not null,
  rubric_version text not null,
  judged_at timestamptz not null default now(),
  primary key (company_id, keyword_norm, location_code, language_code, run_id)
);

-- One keyword plan: what went in, where it is, and the plan the person reviews (campaigns, ad groups, negatives).
create table if not exists ads_keyword_plans (
  id uuid primary key,
  company_id text not null,
  state text not null default 'running',        -- running | ready | failed
  step text,
  inputs jsonb not null,
  result jsonb,
  error text,
  cost_usd numeric(12,4) not null default 0,
  created_by text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists ads_keyword_plans_company on ads_keyword_plans (company_id, created_at desc);
