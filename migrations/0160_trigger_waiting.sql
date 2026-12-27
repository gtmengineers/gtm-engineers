-- 0160_trigger_waiting.sql: a trigger's event is never dropped. Two new states for a trigger's event:
--   waiting  over the trigger's daily cap: starts by itself when there's room (the next day)
--   asked    came in while the app was closed for more than a day: one card asks to run them
--   skipped  the person said to leave it
-- 'capped' stays for the ones dropped before this (they aren't started now).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table trigger_runs drop constraint if exists trigger_runs_state_check;
alter table trigger_runs add constraint trigger_runs_state_check
  check (state in ('started', 'capped', 'failed', 'waiting', 'asked', 'skipped'));
create index if not exists trigger_runs_waiting on trigger_runs (company_id, trigger_id, event_id) where state in ('waiting', 'asked');
