-- 0096_note_until.sql: a note that is true only for a while ("we're at a trade show this week") keeps the last day it
-- holds. From the day after, it is left out of every prompt and of Company › Memory (it stays in the table). Notes
-- without one hold until they are forgotten or replaced, as before.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

alter table memory_notes add column if not exists until date;
