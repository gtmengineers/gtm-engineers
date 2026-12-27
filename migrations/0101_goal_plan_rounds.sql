-- 0101_goal_plan_rounds.sql: each run (round) of a Chief's plan keeps the steps it started with.
-- An edit to a running plan (its steps, title, time or limit) no longer stops the round that is going: the round
-- finishes the steps it began with, and the edited steps start with the next round. One row per round, made in the
-- same transaction that numbers the round, keyed by what started it (`occurrence`), so a retried scheduled run never
-- gets a second round:
--   'start'                       the person's yes
--   'schedule:<id>:<epoch>'       one scheduled occurrence (the worker's job key)
--   'job:<id>'                    a Run now from Work › Schedules
--   'legacy:r<n>'                 a round that began before this file (filled from the plan's steps below)
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create table if not exists goal_plan_rounds (
  plan_id uuid not null references goal_plans on delete cascade,
  round int not null,
  occurrence text not null,
  steps jsonb not null,                              -- the plan's steps when the round began (all of them; the round
                                                     -- does the ones that repeat)
  created_at timestamptz not null default now(),
  primary key (plan_id, round),
  unique (plan_id, occurrence)
);

insert into goal_plan_rounds (plan_id, round, occurrence, steps)
select id, round, 'legacy:r' || round, steps from goal_plans where round > 0
on conflict do nothing;
