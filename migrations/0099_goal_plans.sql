-- The Chief of staff runs a goal: one plan per goal, made and edited in the Chief's chat,
-- started only by the person's yes. Each step is handed to one agent (as that agent's own chat ask); a repeating plan
-- has one schedule (agent_schedules id 'plan:<id>', job plan.round) that runs its repeating steps again.
--   goal_plans      the plan: goal, title, ordered steps (agent, what, cost), repeat, spending limit, state, version
--                   (an edit bumps it; Approve names the version it saw, so a stale card never starts a changed plan)
--   goal_plan_runs  one row per step per round: started once (primary key), its job, state, links to what it made
-- Both notify the chat, Work and the plan list so open screens refresh.

create table if not exists goal_plans (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  chat_id text,                                      -- the Chief chat it was made in (progress goes there)
  ask_job uuid,                                      -- the answer that made it
  created_by uuid references users on delete set null,
  goal text not null,
  title text not null,
  state text not null default 'draft' check (state in ('draft', 'running', 'paused', 'done', 'cancelled')),
  steps jsonb not null default '[]',
  repeat jsonb,                                      -- { frequency, weekday?, monthDay?, time } or null (runs once)
  limit_usd numeric not null default 0,              -- most it may spend in a month
  version int not null default 1,
  round int not null default 0,                      -- 1 = the first run; each scheduled run adds one
  paused_why text,
  approved_by uuid references users on delete set null,
  approved_at timestamptz,
  check_at timestamptz,                              -- when the Chief checks back
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists goal_plans_company on goal_plans (company_id, created_at desc);
create index if not exists goal_plans_check on goal_plans (check_at) where state in ('running', 'paused');

create table if not exists goal_plan_runs (
  plan_id uuid not null references goal_plans on delete cascade,
  round int not null,
  n int not null,                                    -- the step's number (1-based)
  company_id uuid not null references workspaces on delete cascade,
  agent text not null,
  state text not null default 'running' check (state in ('running', 'waiting', 'done', 'failed', 'skipped')),
  job_id uuid,                                       -- the agent's chat ask for this step
  tries int not null default 0,                      -- a step started again after it stopped (Try again)
  version int not null default 1,                    -- the plan's version it ran under (steps changed mid-run apply from the next run)
  chat_id text,
  note text,
  links jsonb not null default '[]',                 -- [{ label, href }] what it made
  cost_usd numeric not null default 0,
  started_at timestamptz not null default now(),
  done_at timestamptz,
  primary key (plan_id, round, n)
);
create index if not exists goal_plan_runs_job on goal_plan_runs (job_id);

create or replace function pipeline.goal_plans_changed() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from new_rows loop
    perform pipeline.notify_views(r.company_id, array['chief.asks', 'chief.chat', 'chief.plans', 'frame.work']);
  end loop;
  return null;
end $$;
drop trigger if exists goal_plans_changed_ins on goal_plans;
drop trigger if exists goal_plans_changed_upd on goal_plans;
drop trigger if exists goal_plan_runs_changed_ins on goal_plan_runs;
drop trigger if exists goal_plan_runs_changed_upd on goal_plan_runs;
create trigger goal_plans_changed_ins after insert on goal_plans referencing new table as new_rows for each statement execute function pipeline.goal_plans_changed();
create trigger goal_plans_changed_upd after update on goal_plans referencing new table as new_rows for each statement execute function pipeline.goal_plans_changed();
create trigger goal_plan_runs_changed_ins after insert on goal_plan_runs referencing new table as new_rows for each statement execute function pipeline.goal_plans_changed();
create trigger goal_plan_runs_changed_upd after update on goal_plan_runs referencing new table as new_rows for each statement execute function pipeline.goal_plans_changed();
