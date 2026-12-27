-- 0100_every_two_weeks.sql: schedules can repeat every two weeks.
-- 'biweekly' runs on its weekday at its time, each run exactly 14 days after the one before (the worker steps from the
-- run it just queued, not from today). Plans keep their repeat in goal_plans.repeat (jsonb), so only this check changes.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table agent_schedules drop constraint if exists agent_schedules_frequency_check;
alter table agent_schedules add constraint agent_schedules_frequency_check check (frequency in ('every15', 'hourly', 'every4h', 'every6h', 'daily', 'weekdays', 'weekly', 'biweekly', 'monthly'));
