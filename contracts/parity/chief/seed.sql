-- Two identical companies for the actions check: "Act A" (pressed through the app) and "Act B" (through Rust).
create table if not exists pipeline.job_queue (
  id bigserial primary key, task text not null, payload jsonb not null default '{}', key text unique, priority int not null default 0,
  run_at timestamptz not null default now(), attempts int not null default 0, max_attempts int not null default 25, last_error text,
  locked_by text, locked_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now());
create or replace function pg_temp.seed3b(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editor3b@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer3b@example.com', '') on conflict (email) do update set name = '' returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into wh.records (company_id, area, kind, key, doc, sort) values
    (c, 'frame', 'frame.COMPANY', '=', '{"value":{"name":"Old","pitch":"P","extra":1}}', 0),
    (c, 'frame', 'frame.BRAND', '=', '{"value":{"voice":"Plain","colours":["#123"]}}', 0),
    (c, 'frame', 'frame.FACTS', 'f1', '{"value":{"id":"f1","text":"Old fact"}}', 0),
    (c, 'frame', 'frame.CONNECTIONS', 'mine', '{"value":{"id":"mine","tool":"Own","domain":"own.example","state":"on","used":"All"}}', 0),
    (c, 'frame', 'frame.KEYS', 'lob', '{"value":{"tool":"Lob","key":"••••1234"}}', 0),
    (c, 'frame', 'frame.CUSTOM_AGENTS', 'ca-1', '{"value":{"id":"ca-1","name":"Helper","added":"2026-12-01","job":"x"}}', 0),
    (c, 'outbound', 'outbound.DRAFTS', 'd1', '{"value":{"id":"d1","to":"x@y.com","state":"review"}}', 0),
    (c, 'abm', 'abm.ACCOUNTS', 'acc1', '{"value":{"id":"acc1","name":"Globex"}}', 0);
  insert into client_secrets (workspace_id, name, value) values (c, 'key:lob', 'plain-lob-key');
  insert into wh.competitors (company_id, domain, name, watch) values (c, 'acme.com', 'Acme', true), (c, 'zed.io', 'Zed', false);
  insert into company_state (company_id, key, doc, version) values (c, 'search', '{"setup":"website","competitors":[{"domain":"https://www.Acme.com/x","on":true},{"domain":"paused.com","on":false},{"domain":"gone.com"}]}', 3);
  insert into spend_budgets (id, company_id, name, catch_all) values ('bud_' || left(md5(nm), 6), c, 'Marketing', false), ('bp_' || left(md5(nm), 6), c, 'Paused', false);
  update spend_budgets set paused = true where id = 'bp_' || left(md5(nm), 6);
  delete from agent_schedules where company_id = c;
  insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, month_day, time, tz, enabled, locked, next_at) values
    (c, 's.daily', 'search', 'Daily', 'search.rankCheck', '{"a":1}', 'daily', null, null, '09:00', 'America/New_York', true, false, now() + interval '5 hours'),
    (c, 's.locked', 'search', 'Locked', 'search.rankCheck', '{}', 'weekly', 1, null, '09:00', 'America/New_York', true, true, now() + interval '2 days'),
    (c, 's.off', 'pr', 'Off one', 'pr.findIdeas', '{}', 'monthly', null, 3, '07:15', 'America/New_York', false, false, null);
  insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, action, alt_action) values
    (c, 'w.job', 'search', 'needs', 'Run a job', null, '{"label":"Go"}', '{"kind":"job","job":"search.rankCheck","input":{"x":1},"say":"Checking"}', '{"kind":"done","say":"Skipped"}'),
    (c, 'w.jobnosay', 'search', 'needs', 'Job no say', null, null, '{"kind":"job","job":"pages.check","input":{}}', null),
    (c, 'w.done', 'search', 'needs', 'Just done', null, null, '{"kind":"done"}', null),
    (c, 'w.action', 'chief', 'needs', 'Save name', null, null, '{"kind":"action","name":"frame.saveMe","body":{"name":"  Card   Person "},"say":"Saved"}', null),
    (c, 'w.ownerOnly', 'chief', 'needs', 'Owner thing', null, null, '{"kind":"action","name":"frame.removeKey","body":{"tool":"Lob"},"say":"Removed"}', null),
    (c, 'w.unwired', 'chief', 'needs', 'Unwired', null, null, '{"kind":"action","name":"nope.nope","body":{},"say":"x"}', null),
    (c, 'w.draft', 'outbound', 'needs', 'Approve draft', null, null, '{"kind":"approveDraft","id":"d1"}', null),
    (c, 'w.notnow', 'abm', 'needs', 'Rep says', null, null, '{"kind":"notNow","account":"acc1","rep":"Rita","what":"pricing"}', null),
    (c, 'w.pause', 'abm', 'needs', 'Pause it', null, null, '{"kind":"pause","account":"acc1"}', null),
    (c, 'w.none', 'abm', 'needs', 'Old card', null, null, null, null),
    (c, 'w.gone', 'abm', 'done', 'Was done', 'x', null, null, null);
  insert into team_chats (company_id, id, name, goal, people, agents, created_by) values
    (c, 'launch', 'Launch', '{"text":"Ship"}', array[o::text, e::text], array['search'], o);
  insert into chat_messages (company_id, chat_id, id, author, text, event, thinking, mentions, at) values
    (c, 'launch', 'm1', o::text, 'Mine', null, false, '{}', 'Mon 9:00'),
    (c, 'launch', 'm2', e::text, 'Eddie''s', null, false, '{}', 'Mon 9:01'),
    (c, 'launch', 'ap1', 'search', null, '{"k":"approve","action":{"name":"frame.saveSetup","body":{"agent":"search","part":"voice","value":{"tone":"warm"}}}}', false, '{}', 'x'),
    (c, 'launch', 'ap2', 'search', null, '{"k":"approve"}', false, '{}', 'x'),
    (c, 'launch', 'ap3', 'search', null, '{"k":"approve","done":"Approved earlier"}', false, '{}', 'x'),
    (c, 'launch', 'ap4', 'search', null, '{"k":"approve","action":{"name":"frame.invite","body":{"email":"x@y.com"}}}', false, '{}', 'x'),
    (c, 'launch', 'ap5', 'search', null, '{"k":"approve","action":{"name":"nope.x","body":{}}}', false, '{}', 'x');
end $$;
delete from wh.competitors where company_id in (select id from workspaces where name in ('New Co', 'Act A', 'Act B'));
delete from wh.records where company_id in (select id from workspaces where name in ('New Co', 'Act A', 'Act B'));
delete from workspaces where name = 'New Co' and domain = 'www.new.example';
select pg_temp.seed3b('Act A');
select pg_temp.seed3b('Act B');
-- On top of seed-3b.sql: what the Chief's jobs read, for "Act A" and "Act B".
create or replace function pipeline.install_handover() returns boolean language sql as $$ select false $$;
create or replace function pg_temp.seed3b2(nm text) returns void language plpgsql as $$
declare c uuid := (select id from workspaces where name = nm);
begin
  delete from agent_schedules where company_id = c and id like 'c.%';
  insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, time, tz, enabled, next_at) values
    (c, 'c.brief', 'chief', 'Brief now', 'chief.brief', '{}', 'daily', null, '07:00', 'America/New_York', true, now() + interval '20 hours'),
    (c, 'c.weekly', 'chief', 'Weekly now', 'chief.weekly', '{"week":"2026-12-14"}', 'weekly', 1, '08:00', 'America/New_York', true, now() + interval '20 hours'),
    (c, 'c.team', 'chief', 'Team now', 'chief.teamReview', '{}', 'daily', null, '09:00', 'America/New_York', true, now() + interval '20 hours'),
    (c, 'c.fail', 'chief', 'Fails', 'chief.chatAnswer', '{"userId":"bad","chatId":"launch","msgId":"t1","agent":"search","ask":"x"}', 'daily', null, '09:00', 'America/New_York', true, now() + interval '20 hours'),
    (c, 'c.due', 'chief', 'Due now', 'chief.brief', '{}', 'daily', null, '07:00', 'America/New_York', false, now() - interval '1 minute');
  update agent_schedules set budget_id = 'bud_' || left(md5(nm), 6) where company_id = c and id = 'c.brief';
  -- Last week's work: two runs and two paid steps, the week before one run.
  insert into jobs (company_id, kind, why, input, state, done_at, note, cost_usd) values
    (c, 'linkedin.planWeek', 'asked', '{}', 'done', '2026-12-15 15:00+00', 'Planned', 0.5),
    (c, 'linkedin.planWeek', 'asked', '{}', 'done', '2026-12-16 15:00+00', 'Planned', 0.25),
    (c, 'search.rankCheck', 'schedule', '{}', 'done', '2026-12-17 15:00+00', 'Ranks', 0),
    (c, 'pr.findIdeas', 'asked', '{}', 'done', '2026-12-09 15:00+00', 'Ideas', 0);
  insert into ledger (company_id, agent, action_key, credits, usd_cost, status, at) values
    (c, 'social', 'linkedin.post', 1, 0.10, 'settled', '2026-12-15 16:00+00'),
    (c, 'competitors', 'competitors.read', 1, 0.02, 'settled', '2026-12-18 16:00+00');
  -- ABM records for the team review (an older company with warehouse accounts and no ABM document).
  delete from wh.records where company_id = c and kind like 'abm.%';
  insert into wh.records (company_id, area, kind, key, doc, sort) values
    (c, 'abm', 'abm.ACCOUNTS', 'a1', '{"value":{"id":"a1","name":"Initech","icp":"Ops","tier":1,"stage":"Aware","score":30,"engaged":2,"owner":"Rita"}}', 0),
    (c, 'abm', 'abm.ACCOUNTS', 'a2', '{"value":{"id":"a2","name":"Hooli Labs","icp":"Ops","tier":2,"stage":"Target","score":10,"engaged":0,"owner":"Sam"}}', 1),
    (c, 'abm', 'abm.ACCOUNTS', 'a3', '{"value":{"id":"a3","name":"Vandelay","icp":"Small","tier":3,"stage":"Target","score":0,"engaged":0,"owner":"Sam"}}', 2),
    (c, 'abm', 'abm.PEOPLE', 'p1', '{"value":{"id":"p1","account":"a1","name":"Ann Lee","role":"Economic buyer","title":"CFO","touch":"none","email":"verified"}}', 0),
    (c, 'abm', 'abm.PEOPLE', 'p2', '{"value":{"id":"p2","account":"a1","name":"Bo Chen","role":"Champion","title":"Ops lead","touch":"connected","email":"guess"}}', 1),
    (c, 'abm', 'abm.SIGNALS', 's1', '{"value":{"account":"a1","type":"Visit","text":"Pricing page twice","strength":"Strong","date":"Dec 20"}}', 0),
    (c, 'abm', 'abm.SIGNALS', 's2', '{"value":{"account":"a1","type":"Intent","text":"Researching CLM","strength":"Strong","date":"Dec 21"}}', 1),
    (c, 'abm', 'abm.SIGNALS', 's3', '{"value":{"account":"a2","type":"Time on site","text":"4 min on docs","strength":"Weak","date":"Dec 21"}}', 2),
    (c, 'abm', 'abm.SIGNALS', 's4', '{"value":{"account":"a3","type":"Intent","text":"Hiring ops","strength":"Medium","date":"Dec 21"}}', 3),
    (c, 'frame', 'frame.ICPS', 'i-ops', '{"value":{"name":"Ops","tier":1}}', 0);
  delete from team_reviews where company_id = c;
  -- A message waiting for an agent's answer.
  insert into chat_messages (company_id, chat_id, id, author, text, event, thinking, mentions, at) values
    (c, 'launch', 't1', 'search', '', null, true, '{}', 'x'), (c, 'launch', 't2', 'search', '', null, true, '{}', 'x')
  on conflict do nothing;
end $$;
select pg_temp.seed3b2('Act A');
select pg_temp.seed3b2('Act B');
