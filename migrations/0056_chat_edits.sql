-- 0048_chat_edits.sql: live team chat: a message can be edited or deleted by its author (edited_at shows
-- "edited"; a deleted message keeps its place in the thread with no text), and history pages by (created_at, id).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.
alter table chat_messages add column if not exists edited_at timestamptz;
alter table chat_messages add column if not exists deleted_at timestamptz;
-- Who was emailed about an @mention while away, so one message never emails the same person twice.
alter table chat_messages add column if not exists notified text[] not null default '{}';
