-- 0019_data_refusals.sql: every time a data provider refuses a call (out of capacity, limits exceeded, rate
-- limited), one row. The hourly health watch alerts on them, so we hear about it before a customer does.
create table if not exists data_refusals (
  id bigserial primary key,
  at timestamptz not null default now(),
  workspace_id text not null default '',
  endpoint text not null,
  provider text not null,
  status int not null default 0,
  reason text not null default '',
  resets_at timestamptz
);
create index if not exists data_refusals_at on data_refusals (at desc);
