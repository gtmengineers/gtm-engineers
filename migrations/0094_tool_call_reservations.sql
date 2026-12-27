-- 0094_tool_call_reservations.sql: a chat tool call is reserved before it runs (state `started`), so two identical
-- calls at once run once (the other waits for the result) and a crash between the work and its saved result is
-- known: `applied_at` is set in the same transaction as the work's first change, so a retry either re-runs safely
-- (nothing was changed) or says truthfully that it may have gone through, never doing it twice.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

alter table chat_tool_calls alter column result drop not null;
alter table chat_tool_calls add column if not exists state text not null default 'done'
  check (state in ('started', 'done'));
alter table chat_tool_calls add column if not exists holder text;          -- the launch running it
alter table chat_tool_calls add column if not exists applied_at timestamptz; -- its first change committed
