-- 0042_jobs_and_agent_schedules.sql: the new app's jobs and schedules.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
--   jobs              one row per piece of background work (an action, a schedule's run, an event): what was asked,
--                     its state, progress, cost and error. The queue that runs them is graphile-worker (task b_run with
--                     the job's id), added in the same transaction as the row, so a job is never lost or run twice.
--   agent_schedules   each company's schedules in the shape the kit's ScheduleEditor edits (every15 | hourly | daily |
--                     weekly | monthly, weekday, month day, time, on), with next_at worked out by the server. A
--                     minute-level tick (pipeline/b/worker.ts) queues the due ones: one indexed query, no AI.
--                     The old app's `schedules` table (its own cadences and run functions) is left to the old engine.
-- Both send pg_notify('gtm_changed') with the views that show them, so open pages refresh without polling.

create table if not exists jobs (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  kind text not null,                                -- the action or job name, e.g. search.readCompetitors
  why text not null default 'asked' check (why in ('asked', 'schedule', 'event')),
  schedule_id text,
  input jsonb not null default '{}',                 -- never a secret
  state text not null default 'queued' check (state in ('queued', 'running', 'done', 'failed')),
  progress jsonb not null default '{}',
  note text,                                         -- what it found, in plain words (Activity)
  error text,
  cost_usd numeric not null default 0,
  provider text,                                     -- who answered (shown with the cost)
  created_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  started_at timestamptz,
  done_at timestamptz,
  attempts int not null default 0
);
create index if not exists jobs_company_recent on jobs (company_id, created_at desc);
create index if not exists jobs_open on jobs (company_id, kind) where state in ('queued', 'running');

create table if not exists agent_schedules (
  company_id uuid not null references workspaces on delete cascade,
  id text not null,                                  -- e.g. search.competitors.monthly
  agent text not null,
  name text not null,
  job text not null,                                 -- the job kind it queues
  input jsonb not null default '{}',
  frequency text not null check (frequency in ('every15', 'hourly', 'daily', 'weekly', 'monthly')),
  weekday smallint check (weekday between 0 and 6),  -- 0 = Sunday (weekly)
  month_day smallint check (month_day between 1 and 28),
  time text not null default '09:00' check (time ~ '^[0-2][0-9]:[0-5][0-9]$'),
  tz text not null default 'America/New_York',
  enabled boolean not null default false,
  price text,                                        -- shown on the editor ("$0.66 a run")
  locked boolean not null default false,             -- set by GTM Engineers: the company can't change it
  note text,
  next_at timestamptz,
  last_at timestamptz,
  last_status text,
  last_job uuid,
  updated_by uuid references users on delete set null,
  updated_at timestamptz not null default now(),
  primary key (company_id, id)
);
create index if not exists agent_schedules_due on agent_schedules (next_at) where enabled;

-- "These views changed" for a company. Payload: keys only.
create or replace function pipeline.notify_views(cid uuid, views text[]) returns void language sql as $$
  select pg_notify('gtm_changed', json_build_object('company', cid, 'views', views, 'version', (extract(epoch from clock_timestamp()) * 1000)::bigint)::text)
$$;

create or replace function pipeline.jobs_changed() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from (select company_id from new_rows) x loop
    perform pipeline.notify_views(r.company_id, array['frame.activity', 'frame.work']);
  end loop;
  return null;
end $$;
drop trigger if exists jobs_changed_ins on jobs;
drop trigger if exists jobs_changed_upd on jobs;
create trigger jobs_changed_ins after insert on jobs referencing new table as new_rows for each statement execute function pipeline.jobs_changed();
create trigger jobs_changed_upd after update on jobs referencing new table as new_rows for each statement execute function pipeline.jobs_changed();

create or replace function pipeline.agent_schedules_changed() returns trigger language plpgsql as $$
declare r record;
begin
  if tg_op = 'DELETE' then
    for r in select distinct company_id from old_rows loop perform pipeline.notify_views(r.company_id, array['frame.schedules', 'frame.scheduledJobs', 'frame.activity']); end loop;
  else
    for r in select distinct company_id from new_rows loop perform pipeline.notify_views(r.company_id, array['frame.schedules', 'frame.scheduledJobs', 'frame.activity']); end loop;
  end if;
  return null;
end $$;
drop trigger if exists agent_schedules_changed_ins on agent_schedules;
drop trigger if exists agent_schedules_changed_upd on agent_schedules;
drop trigger if exists agent_schedules_changed_del on agent_schedules;
create trigger agent_schedules_changed_ins after insert on agent_schedules referencing new table as new_rows for each statement execute function pipeline.agent_schedules_changed();
create trigger agent_schedules_changed_upd after update on agent_schedules referencing new table as new_rows for each statement execute function pipeline.agent_schedules_changed();
create trigger agent_schedules_changed_del after delete on agent_schedules referencing old table as old_rows for each statement execute function pipeline.agent_schedules_changed();
