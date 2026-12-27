-- 0131_any_repeat.sql: a schedule can repeat any way a person asks for ("Don't set unnecessary arbitrary
-- rules"): several weekdays, several times a day, every N days, weeks or months, the last day of the month,
-- the nth or last weekday of the month. Those are frequency 'custom' with the whole repeat in `rule` (jsonb:
-- `{ unit, every, weekdays?, monthDays?, nth?, times }`, see b/repeat.rs); `time` keeps the first of its times. The
-- schedules saved before keep their columns and read as they did. A monthly day can be 29 to 31: it runs on the last
-- day of a shorter month.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table agent_schedules add column if not exists rule jsonb;
alter table agent_schedules drop constraint if exists agent_schedules_frequency_check;
alter table agent_schedules add constraint agent_schedules_frequency_check check (frequency in ('every15', 'hourly', 'every4h', 'every6h', 'daily', 'weekdays', 'weekly', 'biweekly', 'monthly', 'custom'));
alter table agent_schedules drop constraint if exists agent_schedules_rule_check;
alter table agent_schedules add constraint agent_schedules_rule_check check (frequency <> 'custom' or jsonb_typeof(rule) = 'object');
alter table agent_schedules drop constraint if exists agent_schedules_month_day_check;
alter table agent_schedules add constraint agent_schedules_month_day_check check (month_day between 1 and 31);
