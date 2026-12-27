-- 0090_run_leases.sql: work that can't get stuck. Every running job has an owner (the app
-- launch that runs it), a fence number and a lease that runs out after 5 minutes unless its owner renews it every
-- minute. A crash, a quit or a laptop asleep lets the lease run out; a sweep then hands the work back or marks it
-- interrupted, and a write from the old owner (fence moved on) changes nothing. One chat runs one answer at a time, a
-- send carries the screen's own key so a double click or a second window queues it once, and a run's progress
-- (text as it arrives, tool steps, retries) is kept as numbered events a reload can replay.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

-- The background queue: a lease instead of a 4-hour stale lock.
alter table pipeline.job_queue add column if not exists lease_expires_at timestamptz;
alter table pipeline.job_queue add column if not exists fence bigint not null default 0;
alter table pipeline.job_queue add column if not exists interrupted int not null default 0;
create index if not exists job_queue_lease on pipeline.job_queue (lease_expires_at) where locked_at is not null;

-- The app's jobs: who runs it now, until when.
alter table jobs add column if not exists lease_owner text;
alter table jobs add column if not exists lease_fence bigint not null default 0;
alter table jobs add column if not exists lease_expires_at timestamptz;
alter table jobs add column if not exists heartbeat_at timestamptz;
-- The screen's key for one send (a double click or a second window sends it once) and the chat an answer is for.
alter table jobs add column if not exists client_key text;
alter table jobs add column if not exists chat_id text;
create unique index if not exists jobs_client_key on jobs (company_id, client_key) where client_key is not null;
-- One answer at a time per chat.
create unique index if not exists jobs_one_live_ask on jobs (company_id, chat_id)
  where kind = 'chief.ask' and chat_id is not null and state in ('queued', 'running');
create index if not exists jobs_running_lease on jobs (lease_expires_at) where state = 'running';

-- A run's events, in order: text (a piece of the answer), tool (a step started or done), retry (waiting N s), status,
-- session (the CLI's session id, for Continue), done, failed, stopped.
create table if not exists run_events (
  run_id uuid not null references jobs on delete cascade,
  seq int not null,
  kind text not null,
  data jsonb not null default '{}',
  at timestamptz not null default now(),
  primary key (run_id, seq)
);
