-- 0104_added_tool_expiry.sql: an added tool's Approve card expires like every other card.
-- A change through a tool the team added (an MCP server) asked for a yes with a row in added_tool_calls and a card, but
-- nothing ever expired it: a daily plan waiting on it skipped every later round until someone came back. `expires_at`
-- is when the card stops waiting (a day, as built-in cards in a chat); the minute sweep turns an unanswered one into
-- `expired` together with its card, and its plan step hears it. A yes after that time is refused.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table added_tool_calls add column if not exists expires_at timestamptz;
alter table added_tool_calls drop constraint if exists added_tool_calls_state_check;
alter table added_tool_calls add constraint added_tool_calls_state_check
  check (state in ('asked', 'running', 'done', 'failed', 'declined', 'unknown', 'expired'));
-- Cards already waiting get their day from when they were asked.
update added_tool_calls set expires_at = created_at + interval '1 day' where state = 'asked' and expires_at is null;
create index if not exists added_tool_calls_asked on added_tool_calls (expires_at) where state = 'asked';
