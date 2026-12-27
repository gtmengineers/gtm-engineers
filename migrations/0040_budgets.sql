-- 0016_budgets.sql: named spend_budgets drawn from the company wallet. Each is a monthly limit in dollars for some
-- people and some areas; a paid run takes from the budget that fits (the person's default, else the most specific, and
-- "Everything else" last) and stops at the limit until an admin gives more or raises it. Limits reset on the 1st (New York).
create table if not exists spend_budgets (
  id text primary key,
  company_id uuid not null references workspaces on delete cascade,
  name text not null,
  limit_usd numeric,                          -- null = no limit
  alert_pct int not null default 80,
  everyone boolean not null default true,     -- or only budget_people
  areas text[] not null default '{}',         -- agent ids; empty = everything
  is_default boolean not null default false,  -- pays first for its people in its areas
  ad_cap_usd numeric,                         -- a rule for the media buyer and Publish, not money we hold
  paused boolean not null default false,
  catch_all boolean not null default false,   -- "Everything else": made for every company, never deleted
  created_at timestamptz not null default now(),
  deleted_at timestamptz
);
create index if not exists spend_budgets_company on spend_budgets (company_id) where deleted_at is null;
create unique index if not exists spend_budgets_one_catch_all on spend_budgets (company_id) where catch_all;

create table if not exists budget_people (
  budget_id text not null references spend_budgets on delete cascade,
  email text not null,
  primary key (budget_id, email)
);

-- Which budget paid for each charge.
alter table ledger add column if not exists budget_id text;
create index if not exists ledger_budget on ledger (budget_id, at) where budget_id is not null;

-- More for this month only ("Give $200 once").
create table if not exists budget_extras (
  budget_id text not null references spend_budgets on delete cascade,
  period text not null,                       -- YYYY-MM, New York time
  extra_usd numeric not null default 0,
  primary key (budget_id, period)
);

-- "Ask for more": a person asks, an admin gives once, raises the limit or declines.
create table if not exists budget_requests (
  id text primary key,
  company_id uuid not null references workspaces on delete cascade,
  budget_id text not null references spend_budgets on delete cascade,
  email text not null,
  name text not null default '',
  amount_usd numeric not null,
  why text not null default '',
  state text not null default 'asked',        -- asked | given | raised | declined
  note text not null default '',
  decided_by text,
  created_at timestamptz not null default now(),
  decided_at timestamptz
);
create index if not exists budget_requests_open on budget_requests (company_id) where state = 'asked';

-- "Pay from": the budget a person picked for an area (every paid button in that area uses it).
create table if not exists budget_prefs (
  company_id uuid not null references workspaces on delete cascade,
  email text not null,
  area text not null,
  budget_id text not null references spend_budgets on delete cascade,
  primary key (company_id, email, area)
);
