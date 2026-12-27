-- 0008_meta_publish.sql: publish to Meta with the customer's own key.
-- The customer makes a system-user key in their own Meta Business account (no app review for their own accounts) and
-- pastes it once. It's sealed (AES-256-GCM); only the last four characters are shown. Every change we make in their ad
-- account goes through ad_writes, one at a time per account: ads are uploaded paused; turning one on waits for a person.
create table if not exists meta_access (
  company_id uuid primary key,
  sealed text not null,
  last4 text not null,
  meta_user text,                      -- the system user's name, as Meta reports it
  scopes text[] not null default '{}',
  expires_at timestamptz,              -- null: never expires
  ad_account_id text, ad_account_name text, currency text,
  page_id text, page_name text,
  pixel_id text, pixel_name text,
  daily_cap_usd numeric,               -- our agents never set a daily budget above this
  status text not null default 'choose',   -- choose (pick the account) | ok | failing
  last_error text,
  checked_at timestamptz,
  connected_by text,
  connected_at timestamptz not null default now()
);

create table if not exists ad_writes (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  platform text not null,              -- meta
  kind text not null,                  -- upload_paused_ad | set_status | set_budget
  payload jsonb not null,
  status text not null default 'queued',   -- needs_approval | queued | running | done | failed | declined
  result jsonb,
  error text,
  attempts int not null default 0,
  not_before timestamptz not null default now(),
  requested_by text not null,          -- a person's email, or the AI app / key that asked
  via text not null default 'app',     -- app | mcp
  decided_by text, decided_at timestamptz,
  created_at timestamptz not null default now(),
  done_at timestamptz
);
create index if not exists ad_writes_due on ad_writes (status, not_before) where status = 'queued';
create index if not exists ad_writes_company on ad_writes (company_id, created_at desc);
