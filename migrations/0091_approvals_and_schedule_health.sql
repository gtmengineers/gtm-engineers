-- 0091_approvals_and_schedule_health.sql: approvals kept in the database and answered once, a
-- record saved before anything goes out (a crash says "may have gone out: check" instead of sending again), and
-- schedules that back off and pause when they keep failing (fix 10).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

-- An Approve card: pending until someone answers (once: a conditional update), or until it expires. A run nobody is
-- watching (a schedule, a trigger) waits 30 minutes; one in a chat up to 24 hours. Expired counts as denied.
create table if not exists approvals (
  id text primary key,                                 -- the card's id: the chat ask's job id, or chat:<chat>:<msg>
  company_id uuid not null references workspaces on delete cascade,
  job_id uuid references jobs on delete cascade,
  title text not null default '',
  action jsonb,                                        -- what runs on a yes
  state text not null default 'pending' check (state in ('pending', 'approved', 'denied', 'expired')),
  attended boolean not null default true,              -- asked in a chat someone is in
  expires_at timestamptz not null,
  answered_by uuid references users on delete set null,
  answered_at timestamptz,
  created_at timestamptz not null default now()
);
create index if not exists approvals_pending on approvals (expires_at) where state = 'pending';

-- Before a send or a spend: a row saying it started; after: done. One left "started" after a crash is turned into
-- "unknown" and the person is told to check before trying again.
create table if not exists side_effects (
  key text primary key,                                -- e.g. approval:<id>
  company_id uuid not null references workspaces on delete cascade,
  job_id uuid references jobs on delete set null,
  what text not null default '',
  state text not null default 'started' check (state in ('started', 'done', 'failed', 'unknown')),
  started_at timestamptz not null default now(),
  done_at timestamptz
);
create index if not exists side_effects_open on side_effects (started_at) where state = 'started';

-- Schedules: failures in a row (of one kind), when to try again, why it was paused.
alter table agent_schedules add column if not exists fail_streak int not null default 0;
alter table agent_schedules add column if not exists fail_kind text;
alter table agent_schedules add column if not exists last_error text;
alter table agent_schedules add column if not exists backoff_until timestamptz;
alter table agent_schedules add column if not exists paused_reason text;
alter table agent_schedules add column if not exists paused_at timestamptz;
