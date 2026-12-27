-- 0054_chief_weekdays_weekly_review.sql: the morning briefing on weekdays and a weekly review on Mondays, for every company
--.
-- Before this only the demo company had the briefing's schedule (scripts/seed-chief.ts); a real company never got one.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.

-- "Weekdays": Monday to Friday at the set time (schedule editor and pipeline/b/schedules.ts).
alter table agent_schedules drop constraint if exists agent_schedules_frequency_check;
alter table agent_schedules add constraint agent_schedules_frequency_check check (frequency in ('every15', 'hourly', 'every4h', 'every6h', 'daily', 'weekdays', 'weekly', 'monthly'));

-- One weekly review per company and week (the Monday it was written for): the week's numbers in code, a few lines from
-- the company's own AI (or a plain template when AI is off or nothing happened).
create table if not exists wh_mart.weekly_review (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  week date not null,                                -- the Monday the review is for
  headline text not null,
  text text not null,
  numbers jsonb not null default '[]',               -- [{ agent, label, now, before }]
  moves jsonb not null default '[]',                 -- [{ agent, line }]
  source text not null check (source in ('template', 'ai')),
  created_at timestamptz not null default now(),
  primary key (company_id, week)
);
alter table wh_mart.weekly_review enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh_mart' and tablename = 'weekly_review' and policyname = 'company_only') then
    create policy company_only on wh_mart.weekly_review for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
end $$;
do $$ begin
  grant select on wh_mart.weekly_review to wh_reader;
exception when others then null; end $$;
drop trigger if exists weekly_review_signal_ins on wh_mart.weekly_review;
drop trigger if exists weekly_review_signal_upd on wh_mart.weekly_review;
create trigger weekly_review_signal_ins after insert on wh_mart.weekly_review referencing new table as new_rows for each statement execute function pipeline.notify_company_views('chief.weekly');
create trigger weekly_review_signal_upd after update on wh_mart.weekly_review referencing new table as new_rows for each statement execute function pipeline.notify_company_views('chief.weekly');

-- The next run in New York time: the next weekday at 07:00, and next Monday at 08:00.
create or replace function chief_next_weekday(t text) returns timestamptz language sql stable as $$
  select min(d + t::time) at time zone 'America/New_York'
    from generate_series(date_trunc('day', now() at time zone 'America/New_York'), date_trunc('day', now() at time zone 'America/New_York') + interval '4 days', interval '1 day') d
   where extract(isodow from d) < 6 and (d + t::time) > (now() at time zone 'America/New_York')
$$;
create or replace function chief_next_monday(t text) returns timestamptz language sql stable as $$
  select min(d + t::time) at time zone 'America/New_York'
    from generate_series(date_trunc('day', now() at time zone 'America/New_York'), date_trunc('day', now() at time zone 'America/New_York') + interval '7 days', interval '1 day') d
   where extract(isodow from d) = 1 and (d + t::time) > (now() at time zone 'America/New_York')
$$;

-- Every company: the briefing on weekdays at 07:00 and the review on Mondays at 08:00, New York time (both changeable in
-- the schedule editor). A company that already has the briefing (the demo) keeps its own timing.
create or replace function add_chief_schedules() returns trigger language plpgsql as $$
begin
  insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, price, next_at)
  values (new.id, 'chief.brief.daily', 'chief', 'Morning briefing', 'chief.brief', 'weekdays', '07:00', true, 'Free on a quiet day', chief_next_weekday('07:00'))
  on conflict do nothing;
  insert into agent_schedules (company_id, id, agent, name, job, frequency, weekday, time, enabled, price, next_at)
  values (new.id, 'chief.weekly', 'chief', 'Weekly review', 'chief.weekly', 'weekly', 1, '08:00', true, 'Free when nothing happened', chief_next_monday('08:00'))
  on conflict do nothing;
  return new;
end $$;
drop trigger if exists workspaces_chief_schedules on workspaces;
create trigger workspaces_chief_schedules after insert on workspaces for each row execute function add_chief_schedules();

insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, price, next_at)
select w.id, 'chief.brief.daily', 'chief', 'Morning briefing', 'chief.brief', 'weekdays', '07:00', true, 'Free on a quiet day', chief_next_weekday('07:00') from workspaces w
on conflict do nothing;
insert into agent_schedules (company_id, id, agent, name, job, frequency, weekday, time, enabled, price, next_at)
select w.id, 'chief.weekly', 'chief', 'Weekly review', 'chief.weekly', 'weekly', 1, '08:00', true, 'Free when nothing happened', chief_next_monday('08:00') from workspaces w
on conflict do nothing;
