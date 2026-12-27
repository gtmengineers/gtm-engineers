-- 0013_media_buyer.sql: the agent media buyer and CRM results sent back to Meta.
-- Rules: one row per company and platform; the buyer suggests moves on our own uploaded ads after each sync, as
-- ad_writes (the same Turn on / Decline list): pause an ad that spent too much for too few leads, raise a winning ad
-- set's budget (never above the daily cap). It may pause on its own if the company says so; raising always waits.
create table if not exists ad_rules (
  company_id uuid not null,
  platform text not null,                       -- meta
  enabled boolean not null default false,
  target_cpl_usd numeric,                       -- what a lead is worth paying
  pause_after_x numeric not null default 2,     -- no lead after spending this many times the target → pause
  pause_cpl_x numeric not null default 2,       -- cost per lead above this many times the target → pause
  min_spend_usd numeric not null default 20,    -- don't judge an ad before it has spent this much
  raise_min_leads int not null default 5,       -- leads before a winner's ad set gets more budget
  raise_pct int not null default 20,
  auto_pause boolean not null default false,    -- pause without asking (raising always asks)
  updated_by text, updated_at timestamptz not null default now(),
  primary key (company_id, platform)
);

-- CRM stage changes sent to Meta's Conversions API: once per contact and stage (event_id), with the email hashed.
alter table meta_access add column if not exists capi_enabled boolean not null default false;
alter table meta_access add column if not exists capi_map jsonb not null default '{"marketingqualifiedlead":"Lead","salesqualifiedlead":"Schedule","customer":"Purchase"}';
create table if not exists conversion_events (
  company_id uuid not null,
  platform text not null,
  event_id text not null,                       -- <crm>:<contact>:<stage>, so a stage is sent once
  event_name text not null,
  contact_ref text not null,
  event_time timestamptz not null,
  status text not null default 'sent',          -- sent | failed
  error text,
  sent_at timestamptz not null default now(),
  primary key (company_id, platform, event_id)
);
