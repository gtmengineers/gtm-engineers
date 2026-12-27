-- 0130_goal_plan_skip_choice.sql: the person's answer to a skipped run of a Chief's plan.
-- When a repeating plan's run comes due while its last run isn't finished, the run is skipped (0102) and the Chief's
-- chat and the plan card now ask what to do: finish the last run first, run the new one now anyway, or skip this one.
-- The answer is kept with the skip, once: a second click, a second window or a retry finds it already answered.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table goal_plan_skips add column if not exists choice text;         -- 'finish' | 'anyway' | 'skip'
alter table goal_plan_skips add column if not exists chosen_at timestamptz;
alter table goal_plan_skips add column if not exists chosen_by uuid;
