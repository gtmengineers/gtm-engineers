-- Moving background tasks from Node (graphile-worker) to Rust one at a time, with no change to Node's code.
-- `pipeline.task_owner` says who runs each task (filled from contracts/tasks.csv by `cargo xtask tasks`). When Node
-- adds a job for a task Rust owns, a trigger on graphile's job table moves it into `pipeline.jobs` in the same
-- transaction, so it is never run twice. Jobs already waiting when a task changes owner finish where they are.
-- Cron jobs from Node's crontab get the key `cron:<task>`, the key Rust's scheduler uses, so the two never double.
-- Removed when Node is retired.
create table if not exists pipeline.task_owner (
  task text primary key,
  owner text not null check (owner in ('node', 'rust')),
  changed_at timestamptz not null default now()
);

create or replace function pipeline.handover_job() returns trigger language plpgsql as $$
declare
  t text;
begin
  select identifier into t from graphile_worker._private_tasks where id = new.task_id;
  if t is null or not exists (select 1 from pipeline.task_owner where task = t and owner = 'rust') then
    return null;
  end if;
  insert into pipeline.jobs (task, payload, key, priority, run_at, max_attempts)
  values (t, coalesce(new.payload::jsonb, '{}'),
          coalesce(new.key, case when new.payload::jsonb ? '_cron' then 'cron:' || t end),
          new.priority, new.run_at, new.max_attempts)
  on conflict (key) do update set payload = excluded.payload, priority = excluded.priority, run_at = excluded.run_at,
    max_attempts = excluded.max_attempts, attempts = 0, last_error = null, updated_at = now()
    where pipeline.jobs.locked_at is null;
  delete from graphile_worker._private_jobs where id = new.id;
  return null;
end $$;

-- graphile creates its tables when Node's worker first starts, which can be after this file runs: the trigger is
-- (re)installed by this function, which the Rust worker calls at start. Safe to call any number of times.
create or replace function pipeline.install_handover() returns boolean language plpgsql as $$
begin
  if to_regclass('graphile_worker._private_jobs') is null then
    return false;
  end if;
  drop trigger if exists handover_job on graphile_worker._private_jobs;
  create trigger handover_job after insert on graphile_worker._private_jobs
    for each row execute function pipeline.handover_job();
  return true;
end $$;

select pipeline.install_handover();
