-- 0103_ledger_job.sql: every charge knows the job it was for.
-- A Chief's plan pauses at its monthly limit by adding up what its steps' work spent. Charges made by an approved
-- action, a chat tool or a job (pictures and videos through the ad engine, data lookups) were kept in the ledger with
-- no link to the job that made them, so a plan's pictures never counted toward its limit. `job_id` is the job (a chat
-- answer, or work an Approve started) the charge was made for, filled when the charge is reserved.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table ledger add column if not exists job_id uuid;
create index if not exists ledger_job on ledger (job_id) where job_id is not null;

-- An added tool's call the app stopped in the middle of (claimed as running, never finished): nobody knows if it ran
-- there. The recovery marks it `unknown` and asks the person to check, never runs it again. `started_at` is when it was
-- taken to running (the card may have waited a day before its yes).
alter table added_tool_calls drop constraint if exists added_tool_calls_state_check;
alter table added_tool_calls add constraint added_tool_calls_state_check
  check (state in ('asked', 'running', 'done', 'failed', 'declined', 'unknown'));
alter table added_tool_calls add column if not exists started_at timestamptz;

-- An Approve card of a plan step that was started again since is no longer current: its yes is
-- refused and its work could never move the plan.
alter table approvals drop constraint if exists approvals_state_check;
alter table approvals add constraint approvals_state_check
  check (state in ('pending', 'approved', 'denied', 'expired', 'superseded'));
