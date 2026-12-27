-- Two identical companies for the ABM / ads / creatives check: "Act A" (pressed through the app) and "Act B" (Rust).
-- Older warehouse ABM records (so ABM's older entry points run; a press later gives each its own ABM document).
create table if not exists pipeline.job_queue (
  id bigserial primary key, task text not null, payload jsonb not null default '{}', key text unique, priority int not null default 0,
  run_at timestamptz not null default now(), attempts int not null default 0, max_attempts int not null default 25, last_error text,
  locked_by text, locked_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now());
create or replace function pipeline.install_handover() returns boolean language sql as $$ select false $$;
create or replace function pg_temp.seed_abm(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editor-abm@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer-abm@example.com', '') on conflict (email) do update set name = '' returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into wh.records (company_id, area, kind, key, doc, sort) values
    (c, 'frame', 'frame.COMPANY', '=', '{"value":{"name":"Fernway Test","pitch":"P"}}', 0),
    (c, 'frame', 'frame.ICPS', 'i-ops', '{"value":{"name":"ops","titles":"COO, VP Ops"}}', 0),
    (c, 'abm', 'abm.ICPS', 'i-small', '{"value":{"name":"Small","titles":""}}', 0),
    (c, 'abm', 'abm.ACCOUNTS', 'a1', '{"value":{"id":"a1","name":"Initech","domain":"initech.com","icp":"Ops","tier":1,"stage":"Aware","size":"200 people","city":"Austin","why":"Pricing visits","owner":"Rita"}}', 0),
    (c, 'abm', 'abm.ACCOUNTS', 'a2', '{"value":{"id":"a2","name":"Hooli Labs","domain":"hooli.com","icp":"Ops Team","tier":2,"stage":"Target","lastTouch":"Webinar","owner":"Sam"}}', 1),
    (c, 'abm', 'abm.ACCOUNTS', 'a3', '{"value":{"id":"a3","name":"Vandelay","domain":"vandelay.io","icp":"Small","tier":3,"stage":"Target","size":"12","city":"NYC","owner":"Sam"}}', 2),
    (c, 'abm', 'abm.PEOPLE', 'p1', '{"value":{"id":"p1","account":"a1","name":"Ann Lee","role":"Economic buyer","title":"CFO","email":"verified"}}', 0),
    (c, 'abm', 'abm.PEOPLE', 'p2', '{"value":{"id":"p2","account":"a1","name":"Bo Chen","role":"Champion","title":"Ops lead","email":"guess"}}', 1),
    (c, 'abm', 'abm.PEOPLE', 'p3', '{"value":{"id":"p3","account":"a2","name":" Cy  Dee","role":"User","title":"Analyst"}}', 2),
    (c, 'outbound', 'table:outbound.list.old', '=', '{"value":{"rows":{"r1":{"id":"r1","cells":{"a":"1"}}},"removed":["r9"],"kept":{"r1":"Keep"}}}', 0);
  -- A LinkedIn Ads app of its own (plain text, as saved before sealing): Connect gives the sign-in link.
  insert into client_secrets (workspace_id, name, value) values (c, 'app.linkedin.client_id', 'li-client-0001'), (c, 'app.linkedin.client_secret', 'li-secret-0001');
  delete from agent_schedules where company_id = c;
  insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, time, tz, enabled, next_at) values
    (c, 's.brand', 'ads', 'Brand', 'ads.brandCheck', '{}', 'weekly', 1, '09:00', 'America/New_York', true, now() + interval '2 days');
  insert into needs_attention (company_id, id, agent, grp, title, action) values
    (c, 'w.air1', 'abm', 'needs', 'Ads 1:1', '{"kind":"job","job":"abm.airCover","input":{"accounts":["a1","a2"],"phase":"awareness"}}'),
    (c, 'w.air2', 'abm', 'needs', 'Ads engage', '{"kind":"job","job":"abm.airCover","input":{"accounts":["a3"],"phase":"engagement"}}'),
    (c, 'w.air3', 'abm', 'needs', 'Ads cluster', '{"kind":"job","job":"abm.airCover","input":{"accounts":["a1","a2"],"phase":"cluster"}}'),
    (c, 'w.air4', 'abm', 'needs', 'Ads retarget', '{"kind":"job","job":"abm.airCover","input":{"accounts":["a3"],"phase":"retarget"}}'),
    (c, 'w.air5', 'abm', 'needs', 'Ads gone', '{"kind":"job","job":"abm.airCover","input":{"accounts":["zz"]}}'),
    (c, 'w.launch0', 'ads', 'needs', 'Launch gone', '{"kind":"job","job":"abm.launchAirCover","input":{"key":"nope"}}'),
    (c, 'w.mail1', 'outbound', 'needs', 'Mail 1', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"a1","person":"p1"}}'),
    (c, 'w.mail2', 'outbound', 'needs', 'Mail 2', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"a2","person":"p3"}}'),
    (c, 'w.mail3', 'outbound', 'needs', 'Mail gone', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"a1","person":"nope"}}'),
    (c, 'w.own1', 'outbound', 'needs', 'Own mail', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"x1","person":"q1"}}'),
    (c, 'w.own2', 'outbound', 'needs', 'Own mail again', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"x1","person":"q1"}}'),
    (c, 'w.own3', 'outbound', 'needs', 'Own no email', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"x1","person":"q2"}}'),
    (c, 'w.own4', 'outbound', 'needs', 'Own gone', '{"kind":"job","job":"abm.draftRepEmail","input":{"account":"x9","person":"q1"}}'),
    (c, 'w.own5', 'abm', 'needs', 'Own ads', '{"kind":"job","job":"abm.airCover","input":{"accounts":["a1"]}}'),
    (c, 'w.own6', 'abm', 'needs', 'Own find', '{"kind":"job","job":"abm.findBuyingGroup","input":{}}'),
    (c, 'w.own7', 'ads', 'needs', 'Own launch', '{"kind":"job","job":"abm.launchAirCover","input":{"key":"air-awareness-a1"}}');
end $$;
delete from wh.records where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from abm_flow where company_id::text in (select id::text from workspaces where name in ('Act A', 'Act B'));
select pg_temp.seed_abm('Act A');
select pg_temp.seed_abm('Act B');
