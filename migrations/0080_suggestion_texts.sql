-- 0080_suggestion_texts.sql: suggestion cards in each person's language.
-- A watcher writes a card once; its title, why and "from …" line are kept here as messages (the English text with
-- named placeholders and the values) so each person sees them in their own language, even after switching. The
-- title/why/source columns keep the English. Cards made before this have none and show their English.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.
alter table suggestions add column if not exists texts jsonb;
