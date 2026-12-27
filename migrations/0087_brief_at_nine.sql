-- The morning briefing's default time is 09:00 everywhere (the brief's own default). New companies get it at 09:00, and
-- companies still on the old 07:00 default move to 09:00; a time someone picked stays.
create or replace function add_chief_schedules() returns trigger language plpgsql as $$
begin
  insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, price, next_at)
  values (new.id, 'chief.brief.daily', 'chief', 'Morning briefing', 'chief.brief', 'weekdays', '09:00', true, 'Free on a quiet day', chief_next_weekday('09:00'))
  on conflict do nothing;
  insert into agent_schedules (company_id, id, agent, name, job, frequency, weekday, time, enabled, price, next_at)
  values (new.id, 'chief.weekly', 'chief', 'Weekly review', 'chief.weekly', 'weekly', 1, '08:00', true, 'Free when nothing happened', chief_next_monday('08:00'))
  on conflict do nothing;
  return new;
end $$;

update agent_schedules set time = '09:00', next_at = chief_next_weekday('09:00')
 where id = 'chief.brief.daily' and time = '07:00';
