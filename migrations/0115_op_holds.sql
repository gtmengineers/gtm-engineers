-- 0115_op_holds.sql: a paid multi-stage run keeps its hold and what it finished.
-- Competitor research and the site-structure read held their charge only in the running task: a quit left the hold
-- `reserved` for good (it kept counting against the budget), and the next run made a second one. A forced re-read
-- also bought again the pairs it had already re-read. Now each run writes one row per operation (company, month,
-- reason, what it reads) with its hold, the cost of the finished part and the finished units, in the same commit as
-- the hold. The run after a restart adopts the hold and skips the finished units; the sweep settles a hold nobody
-- resumed (the finished part's cost, or refunded when nothing finished).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create table if not exists op_holds (
  op text primary key,
  company_id text not null,
  kind text not null,
  hold_id uuid,
  usd_done double precision not null default 0,
  done jsonb not null default '[]'::jsonb,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists op_holds_updated on op_holds (updated_at);
