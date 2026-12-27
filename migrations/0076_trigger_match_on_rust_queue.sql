-- 0076_trigger_match_on_rust_queue.sql: the app's 0058 (here 0066) queues a triggers.match job from inside the database
-- through graphile-worker, which Rust replaced. Same job row; its run goes on Rust's queue (task b_run, keyed by the
-- job's id, one attempt), as the app's own pipeline/b/jobs.ts does for every other job.
create or replace function pipeline.queue_trigger_match(c uuid) returns void language plpgsql as $$
declare j uuid;
begin
  if exists (select 1 from pipeline.jobs where company_id = c and kind = 'triggers.match' and state = 'queued') then return; end if;
  insert into pipeline.jobs (company_id, kind, why, input) values (c, 'triggers.match', 'event', '{}') returning id into j;
  insert into pipeline.job_queue (task, payload, key, max_attempts) values ('b_run', jsonb_build_object('id', j::text), j::text, 1);
end $$;
