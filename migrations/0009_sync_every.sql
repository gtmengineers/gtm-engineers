-- 0009_sync_every.sql: each company chooses how often each source's numbers refresh (every hour,
-- every day, every 2 days …). Empty = the source's own default.
alter table wh.sources add column if not exists every_minutes int;
