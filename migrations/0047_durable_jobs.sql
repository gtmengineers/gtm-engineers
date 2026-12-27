-- 0039_durable_jobs.sql ("I'll keep doing these releases every now and then ... make sure that this
-- is done properly"): long work never lives only in the web server's memory. Every job is a row: what it was asked
-- (input, never a secret), how far it got (progress: what the screen shows and what a resumed run reuses), and a
-- heartbeat. A release restarts the servers; the worker carries on any job nobody is beating (pipeline/jobs/durable.ts).
create table if not exists durable_jobs (
  id text primary key,
  kind text not null,                                   -- write | ad | site_read | infographic
  owner text not null,                                  -- the company id (or signup:<ip> for a website read before sign-up)
  state text not null default 'running',                -- running | done | failed
  input jsonb not null default '{}',
  progress jsonb not null default '{}',
  error text,
  runs int not null default 1,                          -- 1 + how many times a restart made it carry on
  beat timestamptz not null default now(),
  started_at timestamptz not null default now(),
  done_at timestamptz
);
create index if not exists durable_jobs_running on durable_jobs (beat) where state = 'running';
create index if not exists durable_jobs_owner on durable_jobs (owner, started_at desc);
