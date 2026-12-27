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
-- Agent triggers (part 3b-2b): playbooks a trigger can run, CRM stage names, Work cards that check a page.
-- Act B's trigger matches go on Rust's queue (Rust's own 0076 does this for every company); Act A's on the app's.
create or replace function pipeline.install_handover() returns boolean language sql as $$ select false $$;
create or replace function pipeline.queue_trigger_match(c uuid) returns void language plpgsql as $$
declare j uuid;
begin
  if exists (select 1 from pipeline.jobs where company_id = c and kind = 'triggers.match' and state = 'queued') then return; end if;
  insert into pipeline.jobs (company_id, kind, why, input) values (c, 'triggers.match', 'event', '{}') returning id into j;
  if (select name from pipeline.workspaces where id = c) = 'Act B' then
    insert into pipeline.job_queue (task, payload, key, max_attempts) values ('b_run', jsonb_build_object('id', j::text), j::text, 1);
  else
    perform graphile_worker.add_job('b_run', json_build_object('id', j::text), max_attempts => 1, job_key => j::text);
  end if;
end $$;
create or replace function pg_temp.seedtrg(nm text) returns void language plpgsql as $$
declare c uuid := (select id from workspaces where name = nm);
begin
  insert into playbooks (company_id, id, name, prompt, state) values
    (c, 'pw', 'Page PB', 'Watch a page', 'off'), (c, 'pe', 'Thin PB', 'Watch a thin page', 'off'),
    (c, 'pd', 'Deal PB', 'Work a won deal', 'off'), (c, 'pf', 'No page PB', 'x', 'off');
  insert into playbooks (company_id, id, name, prompt, state, goal) values (c, 'goalpb', 'Goal PB', 'x', 'off', '{"budget":100}');
  insert into company_state (company_id, key, doc, version) values (c, 'crm_stages', '{"default":{"appt":"Demo booked","2":"Closed won","new":"New"}}', 1);
  insert into needs_attention (company_id, id, agent, grp, title, primary_action, action) values
    (c, 'w.pc1', 'chief', 'needs', 'Look at the page', '{"label":"Go"}', '{"kind":"job","job":"pages.check","input":{"triggerId":"trg_page1"},"say":"Looking"}'),
    (c, 'w.pc2', 'chief', 'needs', 'Look again', '{"label":"Go"}', '{"kind":"job","job":"pages.check","input":{"triggerId":"trg_page1"},"say":"Looking"}'),
    (c, 'w.pc3', 'chief', 'needs', 'Look a third time', '{"label":"Go"}', '{"kind":"job","job":"pages.check","input":{"triggerId":"trg_page1"},"say":"Looking"}');
end $$;
select pg_temp.seedtrg('Act A');
select pg_temp.seedtrg('Act B');
