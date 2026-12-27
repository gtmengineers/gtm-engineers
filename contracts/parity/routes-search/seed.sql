-- Two identical companies for the changed Search routes: "Act A" (pressed through the app) and "Act B" (through Rust).
-- A saved Search workspace with pages at each review step, two cached "Ask the AIs" answers, a teammate to ask.
create or replace function pg_temp.seeds(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editor-r@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer-r@example.com', 'Vic Viewer') on conflict (email) do update set name = excluded.name returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into company_state (company_id, key, doc, version) values (c, 'search', '{"context":{"site":"https://act.example","company":"Act"},
    "competitors":[{"domain":"rival.io"}],
    "pages":[{"id":"p1","keyword":"contract software","state":"brief","outline":["a"],"briefOk":false},
             {"id":"p2","keyword":"clm tools","state":"review","outline":["b"],"briefOk":true},
             {"id":"p3","keyword":"esign","state":"approved","outline":["c"],"briefOk":true}]}', 1);
  insert into company_state (company_id, key, doc, version) values (c, 'gtm', '{"social":{"posts":[{"id":"s1","state":"review","title":"Old one"}]}}', 1);
  insert into needs_attention (company_id, id, agent, grp, title, source) values (c, 'linkedin:approve:gone', 'linkedin', 'needs', 'Approve post: Gone', 'gtm');
  insert into ai_probes (company_id, question, qkey, market, engine, result, cost_usd, created_by) values
    (c, 'What is the best contract software?', 'what is the best contract software?', 'us-en', 'ChatGPT',
     '{"text":"Act and Rival are good.","brands":["Act","Rival"],"youAt":1,"cited":true,"sources":[{"domain":"act.example","url":"https://act.example/x"}],"searches":["best contract software"],"named":[],"costUsd":0.0028}', 0.0028, o::text),
    (c, 'What is the best contract software?', 'what is the best contract software?', 'us-en', 'Gemini',
     '{"text":"Rival leads.","brands":["Rival"],"youAt":null,"cited":false,"sources":[],"named":[],"costUsd":0.0024}', 0.0024, o::text);
end $$;
-- Rows other groups leave on the shared Act A/B (their delete triggers write area_versions for a company being deleted).
delete from wh.competitors where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from wh.records where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from review_asks where workspace_id in (select id from workspaces where name in ('Act A', 'Act B'));
select pg_temp.seeds('Act A');
select pg_temp.seeds('Act B');
