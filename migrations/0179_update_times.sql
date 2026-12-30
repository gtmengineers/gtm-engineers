-- How often each signed-in calendar is read, picked on the Data page (null: once a day), as wh.sources already has.
alter table calendar_reads add column if not exists every_minutes int;
