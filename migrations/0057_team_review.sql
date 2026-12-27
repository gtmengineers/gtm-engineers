-- 0049_team_review.sql: agents as a team. One scheduled team review per company reads Postgres only and
-- turns what changed into cards for people; the cards' buttons now run on the server.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.

-- What a card's buttons do on the server: {kind: "job", job, input} | {kind: "done"} | {kind: "notNow", ...}.
alter table needs_attention add column if not exists action jsonb;
alter table needs_attention add column if not exists alt_action jsonb;

-- Every review, kept for the run log and the database budget: what it saw, how many moves, AI used or not, query count.
create table if not exists team_reviews (
  id bigserial primary key,
  company_id uuid not null,
  at timestamptz not null default now(),
  since timestamptz,
  changed int not null default 0,
  moves int not null default 0,
  ai boolean not null default false,
  queries int not null default 0,
  note text
);
create index if not exists team_reviews_company_at on team_reviews (company_id, at desc);

-- "Anything new since the last review?" is one indexed read per company.
create index if not exists records_company_updated on wh.records (company_id, updated_at);

-- Reviews every 6 or 4 hours.
alter table agent_schedules drop constraint if exists agent_schedules_frequency_check;
alter table agent_schedules add constraint agent_schedules_frequency_check check (frequency in ('every15', 'hourly', 'every4h', 'every6h', 'daily', 'weekly', 'monthly'));

-- Every company gets the team review, daily at 09:00 New York time from tomorrow (changeable in the schedule editor);
-- new companies get it from the trigger below, whichever path created them.
create or replace function add_team_review() returns trigger language plpgsql as $$
begin
  insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, price, next_at)
  values (new.id, 'chief.teamReview', 'chief', 'Team review', 'chief.teamReview', 'daily', '09:00', true, 'Free when nothing changed',
          ((date_trunc('day', now() at time zone 'America/New_York') + interval '1 day' + time '09:00') at time zone 'America/New_York'))
  on conflict do nothing;
  return new;
end $$;
drop trigger if exists workspaces_team_review on workspaces;
create trigger workspaces_team_review after insert on workspaces for each row execute function add_team_review();

insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, price, next_at)
select w.id, 'chief.teamReview', 'chief', 'Team review', 'chief.teamReview', 'daily', '09:00', true, 'Free when nothing changed',
       ((date_trunc('day', now() at time zone 'America/New_York') + interval '1 day' + time '09:00') at time zone 'America/New_York')
from workspaces w
on conflict do nothing;
