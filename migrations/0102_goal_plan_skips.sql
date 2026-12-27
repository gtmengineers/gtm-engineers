-- 0102_goal_plan_skips.sql: a scheduled run of a Chief's plan that was skipped stays skipped.
-- When a run comes due while the plan's last round isn't finished, that occurrence is skipped and the Chief's chat says
-- "nothing new starts until it is; the next run is on its schedule". The decision is kept here, in the same transaction
-- on the locked plan that made it, so the same occurrence retried after a crash (its job requeued) returns the saved
-- skip instead of starting a round at an unscheduled time once the last round has finished. `occurrence` is the same
-- key as goal_plan_rounds.occurrence ('schedule:<id>:<epoch>' or 'job:<id>').
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create table if not exists goal_plan_skips (
  plan_id uuid not null references goal_plans on delete cascade,
  occurrence text not null,
  round int not null,                                -- the round that wasn't finished
  why text not null,                                 -- what it waited on, as the chat line said
  created_at timestamptz not null default now(),
  primary key (plan_id, occurrence)
);
