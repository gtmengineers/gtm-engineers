-- What a playbook is for, and its number.
--   goal_plans.measure   { kind, name, target?, source? }: what it should bring and where that is counted; the source is
--                        empty until the person picks one (a place that is certain is found each time, never asked)
--   goal_numbers         the count the person gave for the days up to `day`, when nothing connected counts it
--   calendar_bookings    calls booked in their Calendly or Cal.com: which event and when it was booked, nobody's name
--   calendar_reads       how far back each calendar was read, and why the last read failed
alter table goal_plans add column if not exists measure jsonb;

create table if not exists goal_numbers (
  plan_id uuid not null references goal_plans on delete cascade,
  company_id uuid not null references workspaces on delete cascade,
  day date not null,
  value double precision not null check (value >= 0),
  given_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  primary key (plan_id, day)
);

create table if not exists calendar_bookings (
  company_id uuid not null references workspaces on delete cascade,
  source text not null,
  external_id text not null,
  event text not null default '',
  booked_at timestamptz not null,
  cancelled boolean not null default false,
  primary key (company_id, source, external_id)
);
create index if not exists calendar_bookings_when on calendar_bookings (company_id, source, booked_at);

create table if not exists calendar_reads (
  company_id uuid not null references workspaces on delete cascade,
  source text not null,
  covers_from timestamptz,
  last_at timestamptz not null default now(),
  last_error text,
  primary key (company_id, source)
);

create or replace function pipeline.goal_number_changed() returns trigger language plpgsql as $$
begin
  perform pipeline.notify_views(new.company_id, array['chief.plans', 'chief.chat', 'chief.playbookList']);
  return null;
end $$;
do $$
declare t text;
begin
  foreach t in array array['goal_numbers', 'calendar_reads'] loop
    execute format('drop trigger if exists %I_seen on %I', t, t);
    execute format('create trigger %I_seen after insert or update on %I for each row execute function pipeline.goal_number_changed()', t, t);
  end loop;
end $$;
