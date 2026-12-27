-- 0044_chief_work_brief_team_chats.sql: Chief of staff: the one "needs attention" table every
-- agent writes to, Work as one view over it plus running jobs and schedules, the daily brief, and team chats.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
--   needs_attention        what a person has to do or is waiting on (group needs | waiting | done), written by jobs and
--                          actions (a draft to review, a run that failed, a reply to answer). One source for every
--                          needs-you count: the sidebar, each agent's row, Chief's Work and the briefing.
--   wh_mart.work           Work = needs_attention + running/queued jobs + switched-on schedules + jobs done this week.
--   wh_mart.daily_brief    one row per company and day: quiet or not, the text, the lines, template or AI.
--   team_chats, chat_messages, chat_reads   chats with people and agents, threads, read marks (unread and @mentions
--                          per person are worked out from these).
create table if not exists needs_attention (
  company_id uuid not null references workspaces on delete cascade,
  id text not null,
  agent text not null,
  grp text not null check (grp in ('needs', 'waiting', 'done')),
  urgent text check (urgent in ('stopped', 'money', 'reply')),
  title text not null,
  sub text,
  primary_action jsonb,                              -- { label, price? }
  secondary_action jsonb,
  who text,
  source text,                                       -- what made it: job:<id>, plan:<id>, seed…
  created_at timestamptz not null default now(),
  done_at timestamptz,
  primary key (company_id, id)
);
create index if not exists needs_attention_open on needs_attention (company_id, grp, created_at desc);

create or replace view wh_mart.work as
select n.company_id, n.id, n.agent, n.grp, n.urgent, n.title, n.sub, n.primary_action, n.secondary_action, n.who, null::text as progress, n.created_at as at
  from pipeline.needs_attention n where wh_mart.wall(n.company_id) and (n.grp <> 'done' or n.done_at > now() - interval '7 days' or n.done_at is null)
union all
select j.company_id, 'job:' || j.id, split_part(j.kind, '.', 1), 'running', null, coalesce(j.progress->>'title', j.kind), case when j.state = 'queued' then 'queued' else 'running' end, null, null, null,
       case when (j.progress ? 'done') and (j.progress ? 'total') then (j.progress->>'done') || ' of ' || (j.progress->>'total') end, j.created_at
  from pipeline.jobs j where wh_mart.wall(j.company_id) and j.state in ('queued', 'running')
union all
select s.company_id, 'schedule:' || s.id, s.agent, 'scheduled', null, s.name, s.price, null, null, null, null, s.updated_at
  from pipeline.agent_schedules s where wh_mart.wall(s.company_id) and s.enabled
union all
select j.company_id, 'done:' || j.id, split_part(j.kind, '.', 1), 'done', null, coalesce(j.note, j.kind), null, null, null, null, null, j.done_at
  from pipeline.jobs j where wh_mart.wall(j.company_id) and j.state = 'done' and j.done_at > now() - interval '7 days';

create table if not exists wh_mart.daily_brief (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  day date not null,
  quiet boolean not null,
  text text not null,
  items jsonb not null default '[]',                 -- [{ agent, line, open? }]
  source text not null check (source in ('template', 'ai')),
  created_at timestamptz not null default now(),
  primary key (company_id, day)
);
alter table wh_mart.daily_brief enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh_mart' and tablename = 'daily_brief' and policyname = 'company_only') then
    create policy company_only on wh_mart.daily_brief for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
end $$;

create table if not exists team_chats (
  company_id uuid not null references workspaces on delete cascade,
  id text not null,
  name text not null,
  goal jsonb,
  people text[] not null default '{}',               -- user ids
  agents text[] not null default '{}',
  created_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  primary key (company_id, id)
);
create table if not exists chat_messages (
  company_id uuid not null,
  chat_id text not null,
  id text not null,
  thread_id text,                                    -- a reply's parent message
  author text not null,                              -- a user id or an agent key
  text text,
  event jsonb,
  thinking boolean not null default false,
  mentions text[] not null default '{}',             -- user ids and agent keys named with @
  at text,                                           -- as shown ("Mon 9:12")
  created_at timestamptz not null default now(),
  primary key (company_id, chat_id, id),
  foreign key (company_id, chat_id) references team_chats on delete cascade
);
create index if not exists chat_messages_order on chat_messages (company_id, chat_id, created_at);
create table if not exists chat_reads (
  company_id uuid not null,
  chat_id text not null,
  user_id uuid not null references users on delete cascade,
  read_at timestamptz not null default now(),
  primary key (company_id, chat_id, user_id),
  foreign key (company_id, chat_id) references team_chats on delete cascade
);

-- Signals: Work and the agent rows on needs_attention; the briefing on daily_brief; Team chats on any chat write.
create or replace function pipeline.notify_company_views() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from new_rows loop perform pipeline.notify_views(r.company_id, tg_argv::text[]); end loop;
  return null;
end $$;
create or replace function pipeline.notify_company_views_del() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from old_rows loop perform pipeline.notify_views(r.company_id, tg_argv::text[]); end loop;
  return null;
end $$;
do $$ declare t text; v text; begin
  foreach t in array array['needs_attention', 'team_chats', 'chat_messages', 'chat_reads'] loop
    v := case t when 'needs_attention' then '''frame.work'', ''frame.agents'', ''chief.brief''' else '''frame.teamChats''' end;
    execute format('drop trigger if exists %1$s_signal_ins on pipeline.%1$s; drop trigger if exists %1$s_signal_upd on pipeline.%1$s; drop trigger if exists %1$s_signal_del on pipeline.%1$s', t);
    execute format('create trigger %1$s_signal_ins after insert on pipeline.%1$s referencing new table as new_rows for each statement execute function pipeline.notify_company_views(%2$s)', t, v);
    execute format('create trigger %1$s_signal_upd after update on pipeline.%1$s referencing new table as new_rows for each statement execute function pipeline.notify_company_views(%2$s)', t, v);
    execute format('create trigger %1$s_signal_del after delete on pipeline.%1$s referencing old table as old_rows for each statement execute function pipeline.notify_company_views_del(%2$s)', t, v);
  end loop;
end $$;
drop trigger if exists daily_brief_signal_ins on wh_mart.daily_brief;
drop trigger if exists daily_brief_signal_upd on wh_mart.daily_brief;
create trigger daily_brief_signal_ins after insert on wh_mart.daily_brief referencing new table as new_rows for each statement execute function pipeline.notify_company_views('chief.brief');
create trigger daily_brief_signal_upd after update on wh_mart.daily_brief referencing new table as new_rows for each statement execute function pipeline.notify_company_views('chief.brief');
-- Jobs and schedules feed Work too (0042 signals Activity and Work; add the agent rows).
create or replace function pipeline.jobs_changed() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from (select company_id from new_rows) x loop
    perform pipeline.notify_views(r.company_id, array['frame.activity', 'frame.work', 'frame.agents']);
  end loop;
  return null;
end $$;

do $$ begin
  grant select on wh_mart.work, wh_mart.daily_brief to wh_reader;
exception when others then null; end $$;
