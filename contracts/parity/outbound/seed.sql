-- Two identical companies for Outbound, LinkedIn, Newsletter and PR: "Act A" (pressed through the app) and "Act B"
-- (through Rust), each with drafts, leads, mailboxes, ICPs, a LinkedIn week, PR's dismissed ideas and two schedules.
create table if not exists pipeline.job_queue (
  id bigserial primary key, task text not null, payload jsonb not null default '{}', key text unique, priority int not null default 0,
  run_at timestamptz not null default now(), attempts int not null default 0, max_attempts int not null default 25, last_error text,
  locked_by text, locked_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now());
-- The Rust worker's start-up check (the chief group's seed has it too).
create or replace function pipeline.install_handover() returns boolean language sql as $$ select false $$;
create or replace function pg_temp.seed_out(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editorob@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewerob@example.com', '') on conflict (email) do update set name = '' returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into wh.records (company_id, area, kind, key, doc, sort) values
    (c, 'frame', 'frame.COMPANY', '=', '{"value":{"name":"Actco","pitch":"Contract software"}}', 0),
    (c, 'pr', 'setup.pr.topics', '=', '{"value":"contract review, legal ops"}', 0),
    (c, 'outbound', 'outbound.DRAFTS', 'd1', '{"value":{"id":"d1","to":"Jane Doe","company":"Globex","subject":"Hi Jane","body":"Body 1","first":"Saw your post","state":"ready"}}', 0),
    (c, 'outbound', 'outbound.DRAFTS', 'd2', '{"value":{"id":"d2","to":"Raj Patel","company":"Initech","subject":"Hi Raj","body":"Body 2","state":"ready"}}', 1),
    (c, 'outbound', 'outbound.DRAFTS', 'd2b', '{"value":{"id":"d2b","to":"Raj Patel","company":"Initech","subject":"Raj again","body":"Body 2b","state":"approved"}}', 1),
    (c, 'outbound', 'outbound.DRAFTS', 'd3', '{"value":{"id":"d3","to":"Removed Person","company":"Gone","state":"approved"}}', 2),
    (c, 'outbound', 'outbound.DRAFTS', 'd4', '{"value":{"id":"d4","to":"Blocked Guy","company":"Dnc Inc","state":"approved"}}', 3),
    (c, 'outbound', 'outbound.DRAFTS', 'd5', '{"value":{"id":"d5","to":"Mo Lee","company":"Hooli","subject":"Hi Mo","body":"Body 5","state":"approved"}}', 4),
    (c, 'outbound', 'outbound.DRAFTS', 'd6', '{"value":{"id":"d6","to":"Ann Kim","company":"Umbrella","state":"review"}}', 5),
    (c, 'outbound', 'outbound.LEADS', 'l1', '{"value":{"id":"l1","name":"Jane Doe","company":"Globex","domain":"globex.example","email":"","emailState":"none"}}', 0),
    (c, 'outbound', 'outbound.LEADS', 'l2', '{"value":{"id":"l2","name":"Raj Patel","company":"Initech","domain":"initech.example","email":"raj@initech.example","emailState":"verified"}}', 1),
    (c, 'outbound', 'outbound.LEADS', 'l3', '{"value":{"id":"l3","name":"Removed Person","company":"Gone","domain":"gone.example","email":"rp@gone.example","emailState":"verified"}}', 2),
    (c, 'outbound', 'outbound.LEADS', 'l4', '{"value":{"id":"l4","name":"Blocked Guy","company":"Dnc Inc","domain":"dnc.example","email":"bg@dnc.example","emailState":"verified"}}', 3),
    (c, 'outbound', 'outbound.LEADS', 'l5', '{"value":{"id":"l5","name":"Mo Lee","company":"Hooli","domain":"hooli.example","emailState":"none"}}', 4),
    (c, 'outbound', 'outbound.LEADS', 'l6', '{"value":{"id":"l6","name":"Ann Kim","company":"Umbrella","domain":"umbrella.example","emailState":"risky"}}', 5),
    (c, 'outbound', 'outbound.LEADS', 'l7', '{"value":{"id":"l7","name":"Zed Quinn","company":"Zed","domain":"zed.example","emailState":"none"}}', 6),
    (c, 'outbound', 'outbound.LEADS', 'l8', '{"value":{"id":"l8","name":"Pat Ortiz","company":"Ortiz Co","domain":"ortiz.example","emailState":"none"}}', 7),
    (c, 'outbound', 'table:outbound.leads', '=', '{"value":{"removed":["l3"]}}', 0),
    (c, 'outbound', 'outbound.MAILBOXES', 'm1', '{"value":{"who":"sales@act.example","status":"Active"}}', 0),
    (c, 'outbound', 'outbound.MAILBOXES', 'm2', '{"value":{"who":"old@act.example","status":"Paused by you"}}', 1),
    (c, 'outbound', 'outbound.MAILBOXES', 'm3', '{"value":{"who":"not-an-address","status":"Active"}}', 2),
    (c, 'outbound', 'outbound.ICPS', 'icp1', '{"value":{"id":"icp1","name":"Legal ops","titles":"Head of Legal Ops · General Counsel","industry":"Software","size":"50-500","where":"United States"}}', 0),
    (c, 'outbound', 'outbound.ICPS', 'icp2', '{"value":{"id":"icp2","name":"Finance teams","industry":"Fintech"}}', 1),
    (c, 'outbound', 'outbound.REPLIES', 'r0', '{"value":{"id":"r0","name":"Someone Else","company":"X","intent":"Not now","age":"2 days","text":"Later","draft":""}}', 0),
    (c, 'linkedin', 'linkedin.WEEK', 'w-a', '{"value":{"id":"w-a","day":"Mon","date":"Dec 28","time":"8:30 AM","who":"page","format":"Text","title":"Approve me","status":"To approve","why":"x"}}', 0),
    (c, 'linkedin', 'linkedin.WEEK', 'w-b', '{"value":{"id":"w-b","day":"Tue","date":"Dec 29","time":"8:30 AM","who":"page","format":"Text","title":"Already scheduled","status":"Scheduled","why":"x"}}', 1),
    (c, 'linkedin', 'linkedin.WEEK', 'w-c', '{"value":{"id":"w-c","day":"Wed","date":"Dec 30","time":"8:30 AM","who":"page","format":"Poll","title":"Just planned","status":"Planned","why":"x"}}', 2),
    (c, 'linkedin', 'linkedin.WEEK', 'w-d', '{"value":{"id":"w-d","day":"Thu","date":"Dec 31","time":"8:30 AM","who":"me","format":"Text","title":"From me","status":"Scheduled","why":"x"}}', 3),
    (c, 'linkedin', 'linkedin.POST_TEXT', '=', '{"value":{"w-a":"Old text","w-c":"Planned text"}}', 0),
    (c, 'pr', 'pr.DISMISSED', '=', '{"value":["i1","i3"]}', 0);
  insert into entities (workspace_id, kind, key, attrs) values
    (c, 'company', 'dnc.example', '{"domain":"dnc.example","dnc":"yes"}'),
    (c, 'person', 'mo@hooli.example', '{"email":"someone@else.example","dnc":"yes"}');
  delete from agent_schedules where company_id = c;
  insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, month_day, time, tz, enabled, locked, next_at) values
    (c, 'p.ideas', 'pr', 'Ideas', 'pr.findIdeas', '{}', 'weekly', 1, null, '09:00', 'America/New_York', true, false, now() + interval '2 days'),
    (c, 'n.send', 'newsletter', 'Send', 'newsletter.send', '{}', 'weekly', 2, null, '09:00', 'America/New_York', true, false, now() + interval '2 days'),
    (c, 'l.week', 'linkedin', 'Plan', 'linkedin.planWeek', '{}', 'weekly', 5, null, '09:00', 'America/New_York', true, false, now() + interval '2 days'),
    (c, 'o.find', 'outbound', 'Find', 'outbound.find', '{"icp":"nope","limit":"12"}', 'weekly', 5, null, '09:00', 'America/New_York', true, false, now() + interval '2 days');
end $$;
delete from wh.competitors where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from wh.records where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from entities where workspace_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from trigger_events where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
select pg_temp.seed_out('Act A');
select pg_temp.seed_out('Act B');
