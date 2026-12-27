-- The Rust job runner's queue, replacing graphile-worker one task at a time (routes.csv decides which).
-- A job is a row; a worker claims due rows with FOR UPDATE SKIP LOCKED, runs them, deletes them on success, or sets
-- the next try (exponential backoff) and the error. A unique key de-duplicates: adding a job with a key that is
-- waiting replaces it; a key that is running gets a new job after it (the running one loses the key).
-- Inserts wake idle workers through NOTIFY; the 30 s poll is only the fallback.
create table if not exists pipeline.jobs (
  id bigserial primary key,
  task text not null,
  payload jsonb not null default '{}',
  key text unique,
  priority int not null default 0,
  run_at timestamptz not null default now(),
  attempts int not null default 0,
  max_attempts int not null default 25,
  last_error text,
  locked_by text,
  locked_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
-- Due work, in order. Failed-for-good rows (attempts = max_attempts) stay for a look and drop out of this index.
create index if not exists jobs_due on pipeline.jobs (priority, run_at, id) where locked_at is null and attempts < max_attempts;
create index if not exists jobs_locked on pipeline.jobs (locked_at) where locked_at is not null;

create or replace function pipeline.jobs_notify() returns trigger language plpgsql as $$
begin
  perform pg_notify('pipeline_jobs', new.task);
  return null;
end $$;
drop trigger if exists jobs_notify on pipeline.jobs;
create trigger jobs_notify after insert on pipeline.jobs for each row execute function pipeline.jobs_notify();

-- Schedules: when each one last ran, so a restart runs a missed slot once, never once per missed slot,
-- and only one instance runs it.
create table if not exists pipeline.cron_runs (
  name text primary key,
  last_run_at timestamptz not null
);
