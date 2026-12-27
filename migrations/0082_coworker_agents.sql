-- 0082_coworker_agents.sql: agents that feel like coworkers.
-- Follow-ups: acting on a card books a check-back; later the agent reads the data again and says what came of it.
-- Morning brief: once a day, after the company's brief time, what happened, what needs you, what runs today.
-- A paid weekly check (rank check, AI answers) turned on from a card gets a monthly cap. The nudge remembers who
-- said "keep suggesting this". All of it reads only our own tables.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

-- When the morning brief is made ('HH:MM', the company's time zone; null = 08:30; 'off' = no brief), and the kinds
-- someone chose to keep after "Stop suggesting this?" ({ kind: when }; only hides after that count again).
alter table suggestion_prefs add column if not exists brief_at text
  check (brief_at is null or brief_at = 'off' or brief_at ~ '^[0-2][0-9]:[0-5][0-9]$');
alter table suggestion_prefs add column if not exists kept jsonb not null default '{}'::jsonb;

-- A schedule's monthly cap in dollars (set when it was turned on from a paid card): a run that would go over waits
-- for next month. Null = no cap.
alter table schedules add column if not exists cap_usd numeric(10, 2);

-- One check-back per card acted on: what to look at again (metric + where it stood), and when.
create table if not exists suggestion_checks (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  suggestion_id uuid not null references suggestions on delete cascade,
  agent text not null,
  kind text not null,                               -- the card's kind (search.rankDrop …)
  subject_key text not null,
  metric text not null,                             -- rank | replies | sending | touch | emails | posts | stage | schedule
  baseline jsonb not null default '{}'::jsonb,      -- where it stood when acted on
  acted_at timestamptz not null,
  due_at timestamptz not null,
  tries smallint not null default 0,                -- looked again with nothing new to read (then a week later)
  status text not null default 'waiting' check (status in ('waiting', 'reported', 'dropped')),
  outcome_id uuid references suggestions on delete set null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (suggestion_id)
);
create index if not exists suggestion_checks_due on suggestion_checks (company_id, status, due_at);

-- The morning brief, one a day per company. Its words are messages (shown in each reader's language).
create table if not exists suggestion_briefs (
  company_id uuid not null references workspaces on delete cascade,
  day date not null,                                -- the company's day
  made_at timestamptz not null,
  since timestamptz not null,                       -- "since the last brief"
  texts jsonb not null,                             -- { title, happened: [msg], needs: [msg], open, today: [msg] }
  primary key (company_id, day)
);
