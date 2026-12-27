-- 0038_app_baseline_parts.sql: the parts of the chat-first app's own 0001_baseline.sql and 0017_wallet_dollars.sql that
-- the open-source copy (where Rust's 0001 and 0017 came from) had left out: budgets, wallets, operators, staff, audit
-- log, access requests, AI sign-ins, prices, spend and ops tables, and a few columns. Copied as they are (a column that
-- the app adds inside a create table is an add column here), so this database is the app's own (step 4).

alter table workspaces add column if not exists managed_cap_usd numeric not null default 100;

create table if not exists budgets (
  workspace_id uuid not null references workspaces on delete cascade,
  capability text not null,
  period text not null,
  cap_usd numeric not null,
  spent_usd numeric not null default 0,
  reserved_usd numeric not null default 0,
  primary key (workspace_id, capability, period)
);

create table if not exists budget_reservations (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null,
  capabilities text[] not null,
  period text not null,
  amount_usd numeric not null,
  status text not null default 'held',
  created_at timestamptz not null default now()
);

alter table agent_threads add column if not exists cli_session text;

create table if not exists operators (
  id uuid primary key default gen_random_uuid(),
  name text not null,
  key_hash text unique not null,
  all_clients boolean not null default false,
  workspace_ids uuid[] not null default '{}',
  created_at timestamptz not null default now()
);

alter table functions add column if not exists created_by uuid references operators on delete set null;
alter table site_changes add column if not exists demo boolean not null default false;

alter table workspaces add column if not exists agents text[] not null default '{search,social,newsletter,outbound,creatives}';
alter table workspaces add column if not exists show_credits boolean not null default false;

create table if not exists wallets (
  company_id uuid primary key references workspaces on delete cascade,
  balance_credits numeric not null default 0,
  monthly_grant numeric not null default 0,
  per_agent_limits jsonb not null default '{}',
  alert_at_pct int not null default 80,
  updated_at timestamptz not null default now()
);

create table if not exists credit_grants (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  credits numeric not null,
  reason text not null default '',
  by text not null default '',
  at timestamptz not null default now()
);

create table if not exists audit_log (
  id uuid primary key default gen_random_uuid(),
  actor text not null,
  action text not null,
  target text not null default '',
  detail jsonb not null default '{}',
  at timestamptz not null default now()
);

create table if not exists staff (
  email text primary key,
  role text not null default 'operator',
  added_by text not null default '',
  at timestamptz not null default now()
);

create table if not exists access_requests (
  id uuid primary key default gen_random_uuid(),
  company text not null,
  domain text not null default '',
  name text not null default '',
  email text not null,
  note text not null default '',
  status text not null default 'pending',
  workspace_id uuid references workspaces on delete set null,
  decided_by text,
  decided_at timestamptz,
  created_at timestamptz not null default now()
);
alter table wallets add column if not exists spend_limit numeric;
alter table wallets add column if not exists granted_period text;


alter table workspaces add column if not exists agents text[] not null default array['search','social','newsletter','outbound','creatives'];
alter table access_requests add column if not exists website text not null default '';
alter table access_requests add column if not exists ip text not null default '';

alter table connections alter column provider set default 'composio';

create table if not exists ai_connections (
  user_id text not null,
  company_id uuid not null references workspaces on delete cascade,
  provider text not null,
  status text not null default 'not_connected',
  plan text,
  account text,
  sprite_id text,
  login_url text,
  login_code text,
  connected_at timestamptz,
  last_ok_at timestamptz,
  last_error text,
  updated_at timestamptz not null default now(),
  primary key (user_id, company_id, provider)
);

create table if not exists ai_prefs (
  user_id text not null,
  company_id uuid not null references workspaces on delete cascade,
  prefer text not null default 'claude',
  primary key (user_id, company_id)
);


insert into fixed_costs (name, usd_month, note, sort) values
  ('Fly (web and worker)', 12, 'shared-cpu-2x 1 GB web + shared-cpu-1x worker, Singapore', 1),
  ('Supabase', 0, 'Free now; Pro is $25 a month', 2),
  ('AI machines (Sprites)', 0, 'Per person who connects Claude or ChatGPT; sleeps when idle', 3),
  ('Email (Resend)', 0, 'Free up to 3,000 emails a month', 4),
  ('Tool logins (Composio)', 0, 'Plan price once chosen', 5)
on conflict (name) do nothing;
do $$ begin
  if to_regclass('price_list') is not null then
    update price_list set est_usd = 0.03 where action_key = 'workspace.site_read' and est_usd = 0.07;
    update price_list set est_usd = 0.005 where action_key = 'search.brief' and est_usd = 0.05;
    update price_list set est_usd = 0.2 where action_key = 'search.plan' and est_usd = 0.15;
  end if;
end $$;

alter table access_requests add column if not exists kind text not null default 'company';
alter table access_requests add column if not exists module text;

create table if not exists spend (
  id bigserial primary key,
  at timestamptz not null default now(),
  workspace_id text not null default '',
  kind text not null,
  what text not null default '',
  usd numeric not null default 0,
  seconds numeric not null default 0,
  ref text not null default ''
);
create index if not exists spend_ws_at on spend (workspace_id, at);

alter table workspaces add column if not exists markup_pct numeric not null default 0;
alter table workspaces alter column show_credits set default true;
do $$ begin
  if not exists (select 1 from audit_log where action = 'migrate.101.show_credits') then
    update workspaces set show_credits = true;
    insert into audit_log (actor, action, target) values ('migrate', 'migrate.101.show_credits', 'all');
  end if;
end $$;

create table if not exists company_prices (
  company_id uuid not null references workspaces on delete cascade,
  action_key text not null,
  credits numeric,
  active boolean,
  updated_by text not null default '',
  updated_at timestamptz not null default now(),
  primary key (company_id, action_key)
);
alter table workspaces add column if not exists module_markup jsonb not null default '{}';

create table if not exists ai_selftests (
  id bigserial primary key,
  at timestamptz not null default now(),
  ok boolean not null,
  steps jsonb not null default '[]'
);



create table if not exists db_traffic (
  id bigserial primary key,
  at timestamptz not null default now(),
  total_calls bigint not null,
  top jsonb not null default '[]'
);

create table if not exists ops_alerts (
  key text primary key,
  level text not null default 'warn',
  title text not null,
  detail text not null default '',
  opened_at timestamptz not null default now(),
  last_seen_at timestamptz not null default now(),
  emailed_at timestamptz,
  resolved_at timestamptz
);

-- From 0017_wallet_dollars.sql:
create table if not exists wallet_topups (
  id text primary key,
  company_id uuid not null references workspaces on delete cascade,
  amount_usd numeric not null,
  fee_usd numeric not null default 0,
  paid_usd numeric not null default 0,
  status text not null default 'open',          -- open | paid | failed | canceled
  auto boolean not null default false,          -- made by auto top-up
  session_id text,                              -- the payment page's session
  payment_id text,                              -- the payment, once it went through
  by_email text not null default '',
  created_at timestamptz not null default now(),
  paid_at timestamptz
);
create index if not exists wallet_topups_company on wallet_topups (company_id, created_at desc);
create unique index if not exists wallet_topups_payment on wallet_topups (payment_id) where payment_id is not null;

-- Auto top-up: when the wallet falls below below_usd, add add_usd on the saved card (mandate = the saved-card agreement).
alter table wallets add column if not exists auto_topup boolean not null default false;
alter table wallets add column if not exists auto_below_usd numeric not null default 10;
alter table wallets add column if not exists auto_add_usd numeric not null default 49;
alter table wallets add column if not exists pay_customer_id text;
alter table wallets add column if not exists pay_mandate_id text;
alter table wallets add column if not exists pay_card text not null default '';   -- "Visa ending 4242", for the screen
