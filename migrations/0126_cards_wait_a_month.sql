-- 0126_cards_wait_a_month.sql: an Approve card waits 30 days for its yes.
-- It waited 30 minutes when nobody was watching (a schedule, a trigger), a day in a chat, and a day for an added tool's
-- change, so what a schedule prepared overnight was gone by the morning. New cards get 30 days from the code; cards
-- still waiting get it here, counted from when they were made. Cards that already expired stay as they are (each can
-- be prepared again from its card).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
update approvals set expires_at = created_at + interval '30 days'
 where state = 'pending' and expires_at > now() and expires_at < created_at + interval '30 days';
update added_tool_calls set expires_at = created_at + interval '30 days'
 where state = 'asked' and expires_at > now() and expires_at < created_at + interval '30 days';
