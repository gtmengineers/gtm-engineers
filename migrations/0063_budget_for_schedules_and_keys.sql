-- 0055_budget_for_schedules_and_keys.sql: a schedule and an API key can each name the budget that pays for their runs
-- ('s open "Pay from on schedules and API keys"; "build the team wallet emails and pay from
-- elsewhere"). Empty = the usual pick (the person's own, then Everything else). A deleted budget leaves them empty.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table agent_schedules add column if not exists budget_id text references spend_budgets (id) on delete set null;
alter table api_keys add column if not exists budget_id text references spend_budgets (id) on delete set null;
-- A table run started by an API key keeps paying from the key's budget while its cells run in the background.
alter table runs add column if not exists budget_id text references spend_budgets (id) on delete set null;
