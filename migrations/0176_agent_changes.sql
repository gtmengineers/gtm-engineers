-- The loop: a change an agent (or the person) made, the number it should move, and what came of it.
--   measure   { name, sql, better: up | down, unit?: count | money | rate }: one read-only query on the warehouse's
--             final tables giving one number for the days from {from} up to (not including) {to}
--   before / after   that number for the same number of days before the change and after it
--   undo      what putting it back needs (Google Ads: the blocked searches' own names there)
create table if not exists agent_changes (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  agent text not null,
  kind text not null default 'told',                 -- told (an agent says what changed) | ads.block
  what text not null,
  why text not null default '',
  measure jsonb not null,
  days int not null check (days between 1 and 90),
  before numeric,
  after numeric,
  changed_on date not null,
  due_at timestamptz not null,
  tries smallint not null default 0,
  state text not null default 'waiting' check (state in ('waiting', 'reported', 'undone', 'dropped')),
  verdict text check (verdict in ('better', 'same', 'worse', 'few')),
  undo jsonb,
  chat_id text,
  made_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists agent_changes_due on agent_changes (company_id, state, due_at);

create or replace view wh_mart.fct_change with (security_barrier = true) as
select c.company_id, c.changed_on, c.agent, c.what, c.why, c.measure->>'name' as measured_by, c.days, c.before, c.after, c.state, c.verdict
  from pipeline.agent_changes c where wh_mart.wall(c.company_id);
do $$ begin
  grant select on wh_mart.fct_change to wh_reader;
exception when undefined_object then null; end $$;
