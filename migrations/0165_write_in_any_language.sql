-- 0165_write_in_any_language.sql: "Write in" takes any language, region and tone (a code such as pt-BR, or the person's
-- own words such as "Polish" or "German, informal du"), not only the app's twelve screen languages. The
-- server checks the length. Runs once, in its own transaction, on the next release. Never edit it after it has been
-- applied anywhere: fix forward with a new file.
alter table workspaces drop constraint if exists workspaces_write_in_check;
