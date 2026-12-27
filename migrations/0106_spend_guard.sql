-- 0106_spend_guard.sql: one spending guard for every paid provider request.
--   * ledger.parent_id: a paid request's own hold names the operation hold it belongs to. The request uses what that
--     hold reserved first; when the operation settles, its settled requests are taken into it (status 'absorbed') so
--     nothing counts twice, and when it is refunded its requests stay (costs already incurred are kept).
--   * ledger.own_key: paid on the company's own key with that provider, counted at the listed price.
--   * runs.owner_job, max_usd, spent_usd: a table run keeps the job that started it (its cells spend for that job and
--     its plan) and the most it was priced at; each cell reserves its share of that before it runs.
--   * paid_requests: a submitted provider request keeps its handle (request id, status address) so a restart polls it
--     again instead of buying the same work twice.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table ledger add column if not exists parent_id uuid;
alter table ledger add column if not exists own_key boolean not null default false;
create index if not exists ledger_parent on ledger (parent_id) where parent_id is not null;

alter table runs add column if not exists owner_job uuid;
alter table runs add column if not exists max_usd numeric;
alter table runs add column if not exists spent_usd numeric not null default 0;

create table if not exists paid_requests (
  key text primary key,
  company_id uuid not null references workspaces on delete cascade,
  provider text not null,
  handle jsonb not null default '{}'::jsonb,
  state text not null default 'submitting' check (state in ('submitting', 'submitted', 'done', 'failed')),
  result jsonb,
  hold uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists paid_requests_company on paid_requests (company_id, state);

-- An ad video is its first picture (up to 3 cents) and its clip (19 cents). The listed 20 cents was less than what it
-- buys, and the listed price is now the most it may spend.
update price_list set est_usd = 0.22, credits = 22 where action_key = 'creatives.ad_video' and est_usd = 0.2;
