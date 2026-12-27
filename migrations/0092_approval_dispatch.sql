-- 0092_approval_dispatch.sql: an approved action is never used up without running. The yes
-- and a lasting record of what it starts are kept in one transaction: a side_effects row in state 'queued' with the
-- action and who approved it. Dispatching moves it to 'started' just before anything can reach outside; a crash
-- before that leaves it 'queued' and the next start (or the minute sweep) runs it; a crash after it leaves it
-- 'started', which the sweep turns into 'unknown' ("may have run: check").
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

alter table side_effects drop constraint if exists side_effects_state_check;
alter table side_effects add constraint side_effects_state_check
  check (state in ('queued', 'started', 'done', 'failed', 'unknown'));
alter table side_effects add column if not exists action jsonb;
alter table side_effects add column if not exists approved_by uuid references users on delete set null;
create index if not exists side_effects_queued on side_effects (started_at) where state = 'queued';
