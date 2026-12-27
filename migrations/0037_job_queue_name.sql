-- 0037_job_queue_name.sql: Rust's background queue (0034) was called `jobs`, the name the chat-first app uses for its
-- visible work (one row per action, schedule run or event: state, progress, cost; the app's 0042, here 0050). The app's
-- name wins: the queue becomes `job_queue`, with its sequence, indexes and functions. Rows and the insert trigger stay.
alter table pipeline.jobs rename to job_queue;
alter sequence pipeline.jobs_id_seq rename to job_queue_id_seq;
alter index pipeline.jobs_pkey rename to job_queue_pkey;
alter index pipeline.jobs_key_key rename to job_queue_key_key;
alter index pipeline.jobs_due rename to job_queue_due;
alter index pipeline.jobs_locked rename to job_queue_locked;
alter trigger jobs_notify on pipeline.job_queue rename to job_queue_notify;
alter function pipeline.jobs_notify() rename to job_queue_notify;
-- Postgres 18 names not-null constraints after the table (jobs_task_not_null): give them the queue's name too, so the
-- app's jobs table gets its own names. Older Postgres has no such constraints and skips this.
do $$ declare c text; begin
  for c in select conname from pg_constraint where conrelid = 'pipeline.job_queue'::regclass and conname like 'jobs\_%' loop
    execute format('alter table pipeline.job_queue rename constraint %I to %I', c, 'job_queue' || substr(c, 5));
  end loop;
end $$;

create or replace function pipeline.handover_job() returns trigger language plpgsql as $$
declare
  t text;
begin
  select identifier into t from graphile_worker._private_tasks where id = new.task_id;
  if t is null or not exists (select 1 from pipeline.task_owner where task = t and owner = 'rust') then
    return null;
  end if;
  insert into pipeline.job_queue (task, payload, key, priority, run_at, max_attempts)
  values (t, coalesce(new.payload::jsonb, '{}'),
          coalesce(new.key, case when new.payload::jsonb ? '_cron' then 'cron:' || t end),
          new.priority, new.run_at, new.max_attempts)
  on conflict (key) do update set payload = excluded.payload, priority = excluded.priority, run_at = excluded.run_at,
    max_attempts = excluded.max_attempts, attempts = 0, last_error = null, updated_at = now()
    where pipeline.job_queue.locked_at is null;
  delete from graphile_worker._private_jobs where id = new.id;
  return null;
end $$;
