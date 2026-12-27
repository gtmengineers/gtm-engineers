-- 0017_wallet_dollars.sql: costs in dollars; each logged run names the provider that answered; each company
-- picks a provider per job. Amounts stay in cents in `credits` columns (1 = $0.01, fractions allowed).

-- Which provider answered a run (null when there was none, e.g. the customer's own AI).
alter table ledger add column if not exists provider text;

-- Provider choice per job: the company's default provider (null = best pick) and whether to try the next on a miss.
create table if not exists provider_prefs (
  company_id uuid not null references workspaces on delete cascade,
  job text not null,
  provider text,
  fallback boolean not null default true,
  set_by text not null default '',
  updated_at timestamptz not null default now(),
  primary key (company_id, job)
);
