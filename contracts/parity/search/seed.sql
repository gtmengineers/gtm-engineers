-- Two identical companies for Search's check: "Act A" (pressed through the app) and "Act B" (through Rust),
-- with the Search records, competitors and saved workspace its views, actions and jobs read.
create table if not exists pipeline.job_queue (
  id bigserial primary key, task text not null, payload jsonb not null default '{}', key text unique, priority int not null default 0,
  run_at timestamptz not null default now(), attempts int not null default 0, max_attempts int not null default 25, last_error text,
  locked_by text, locked_at timestamptz, created_at timestamptz not null default now(), updated_at timestamptz not null default now());
-- Rust's worker asks this at start (the install's handover state): none here.
create or replace function pipeline.install_handover() returns boolean language sql as $$ select false $$;
create or replace function pg_temp.seed_search(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'fernway.io') returning id into c;
  insert into users (email, name) values ('editor3b@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer3b@example.com', '') on conflict (email) do update set name = '' returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into wh.competitors (company_id, domain, name, watch, sort, dr, traffic, keywords, pages, links, gaps, ads, ai_named) values
    (c, 'ironclad.com', 'Ironclad', true, 0, 70, 12000, 900, 400, 50, 3, 2, 2),
    (c, 'juro.com', 'Juro', true, 1, null, null, null, null, null, 0, 0, 0),
    (c, 'acme.com', 'Acme', true, 2, 20, 500, 40, 10, 5, 1, 0, 0),
    (c, 'zed.io', 'Zed', false, 3, 10, 100, 10, 2, 1, 0, 0, 0);
  insert into wh.records (company_id, area, kind, key, doc, sort) values
    (c, 'search', 'setting', 'site', '{"value":"fernway.io"}', 0),
    (c, 'search', 'setting', 'promptSuggestions', '{"value":["best clm for startups","how to track renewals"]}', 0),
    (c, 'search', 'setting', 'goal', '{"value":{"goal":"Page one","now":"3","nowSub":"of 10","path":"/x"}}', 0),
    (c, 'search', 'setting', 'pagesOnSite', '{"value":12}', 0),
    (c, 'search', 'setting', 'brand', '{"value":"Fernway+"}', 0),
    (c, 'search', 'tracked', 'contract renewal checklist', '{"kw":"contract renewal checklist","pos":15,"change":0,"best":14,"sv":760,"serp":"Video","country":"United States","spark":"▁▂▃▄▅▆▇▇"}', 0),
    (c, 'search', 'tracked', 'contract management software', '{"kw":"contract management software","change":0,"sv":0,"serp":"Checked on Monday","country":"United States","spark":""}', 1),
    (c, 'search', 'tracked', 'nda template', '{"kw":"nda template","pos":4.4,"change":-1.5,"sv":5400,"serp":"","country":"Canada","spark":"▅"}', 2),
    (c, 'search', 'tracked_off', 'clause library', '{"kw":"clause library","pos":9,"change":2,"best":7,"sv":880,"serp":"Video","country":"United States","spark":"▂▃"}', 0),
    (c, 'search', 'kw_research', 'k1', '{"id":"k1","keyword":"contract renewal process","sv":1300,"kd":24,"cpc":"$6.10","intent":"Learning"}', 0),
    (c, 'search', 'kw_research', 'k2', '{"id":"k2","keyword":"Redlining Software","sv":320,"kd":30,"cpc":"$9.00","intent":"Choosing a tool"}', 1),
    (c, 'search', 'kw_research', 'k3', '{"id":"k3","keyword":"nda template","sv":5400,"kd":40,"cpc":"$1.00","intent":"Learning"}', 2),
    (c, 'search', 'prompt', 'q1', '{"id":"q1","p":"Best contract software for small teams?","topic":"Choosing a tool","chatgpt":"Not named","gemini":"Named · 1 of 3","overview":"Not named","vol":"Steady"}', 0),
    (c, 'search', 'prompt', 'q2', '{"id":"q2","p":"How do I track contract renewals?","topic":"Renewals","chatgpt":"Cited","gemini":"Not named","overview":"Not named","vol":"Moves"}', 1),
    (c, 'search', 'prompt_off', 'q3', '{"id":"q3","p":"Old prompt","topic":"Renewals","chatgpt":"Cited","gemini":"Cited","overview":"Cited","vol":""}', 0),
    (c, 'search', 'named_week', 'Dec 14', '{"label":"Dec 14","chatgpt":1,"gemini":2,"overview":0}', 1),
    (c, 'search', 'named_week', 'Dec 7', '{"label":"Dec 7","chatgpt":0,"gemini":1,"overview":0}', 0),
    (c, 'search', 'plan', 'pl1', '{"id":"pl1","title":"The contract renewal checklist","kw":"Contract Renewal Checklist!","stage":"Idea","due":"Jan 5"}', 0),
    (c, 'search', 'plan', 'pl2', '{"id":"pl2","title":"NDA templates","kw":"nda template","stage":"Planned","due":"Jan 12"}', 1),
    (c, 'search', 'plan', 'pl3', '{"id":"pl3","title":"Clause library guide","kw":"clause library","stage":"Your turn","due":"Jan 19","draft":"# Clauses\n\nA draft."}', 2),
    (c, 'search', 'plan', 'pl4', '{"id":"pl4","title":"Approval workflows","kw":"contract approval workflow","stage":"Approved","due":"Jan 26","draft":"# Approvals\n\nÜber text."}', 3),
    (c, 'search', 'plan', 'pl5', '{"id":"pl5","title":"SaaS contracts","kw":"saas contract","stage":"Published","due":"Dec 1","url":"/guides/saas-contract"}', 4),
    (c, 'search', 'comp_keyword', 'ck1', '{"id":"ck1","keyword":"contract renewal checklist","sv":760,"kd":20,"them":2,"you":13,"url":"https://ironclad.com/a","intent":"Learning"}', 0),
    (c, 'search', 'comp_keyword', 'ck2', '{"id":"ck2","keyword":"clm software","sv":2400,"kd":60,"them":4,"url":"https://ironclad.com/b","intent":"Choosing a tool"}', 1),
    (c, 'search', 'comp_keyword', 'ck3', '{"id":"ck3","keyword":"evergreen clause","sv":300,"kd":10,"them":1,"url":"https://ironclad.com/c","intent":"Learning"}', 2),
    (c, 'search', 'comp_keyword', 'ck4', '{"id":"ck4","keyword":"redline workflow","sv":200,"kd":15,"them":6,"url":"https://ironclad.com/d","intent":"Learning"}', 3),
    (c, 'search', 'comp_keyword', 'ck5', '{"id":"ck5","keyword":"juro pricing","sv":90,"kd":5,"them":1,"you":20,"domain":"juro.com","url":"https://juro.com/p","intent":"Choosing a tool"}', 4),
    (c, 'search', 'comp_page', 'cp1', '{"id":"cp1","url":"https://ironclad.com/a","title":"Renewals","traffic":1200,"keywords":40,"top":"contract renewal"}', 0),
    (c, 'search', 'comp_link', 'cl1', '{"id":"cl1","from":"g2.com","dr":90,"anchor":"Ironclad","to":"https://ironclad.com","first":"Nov 2"}', 0),
    (c, 'search', 'comp_structure', 'cs1', '{"folder":"/blog","pages":120,"traffic":5000}', 0),
    (c, 'search', 'comp_ad', 'ca1', '{"id":"ca1","where":"Google","kw":"clm","text":"Try {name} today","lp":"https://{domain}/demo"}', 0),
    (c, 'search', 'comp_change', 'cc1', '{"id":"cc1","site":"ironclad.com","kind":"new","title":"New renewals page","when":"Dec 18","url":"https://ironclad.com/new","what":"Added a renewals guide"}', 0),
    (c, 'search', 'answer', 'an1', '{"engine":"ChatGPT","named":true,"runs":3,"brands":["Fernway","Juro"],"cites":["g2.com"],"quote":"Fernway is good","prompt":"q1"}', 0),
    (c, 'search', 'answer', 'an2', '{"engine":"Gemini","named":false,"brands":[],"cites":[],"quote":"Juro"}', 1),
    (c, 'search', 'fanout', 'f1', '{"id":"f1","engine":"ChatGPT","q":"{prompt}","top":"g2.com","prompt":"q1"}', 0),
    (c, 'search', 'fanout', 'f2', '{"id":"f2","engine":"Gemini","q":"clm tools","top":"juro.com"}', 1),
    (c, 'search', 'audit', 'au1', '{"id":"au1","url":"/guides/nda","title":"NDA","score":62,"target":80,"clicks":40,"change":12,"pos":7,"kw":"nda template","group":"optimize","fixes":["Add FAQ","Longer intro"]}', 0),
    (c, 'search', 'audit', 'au2', '{"id":"au2","url":"/guides/x","title":"X","score":85,"target":80,"clicks":3,"change":-4,"pos":14,"kw":"x","group":"page2","fixes":[]}', 1),
    (c, 'search', 'gsc_query', 'q1', '{"id":"q1","q":"nda template","clicks":5,"imp":100,"ctr":"5.0%","pos":9,"d":0}', 0),
    (c, 'search', 'clicks_week', 'w1', '{"label":"Nov 16","clicks":10}', 0),
    (c, 'search', 'clicks_week', 'w2', '{"label":"Nov 23","clicks":12}', 1),
    (c, 'search', 'clicks_week', 'w3', '{"label":"Nov 30","clicks":9}', 2),
    (c, 'search', 'clicks_week', 'w4', '{"label":"Dec 7","clicks":15}', 3),
    (c, 'search', 'clicks_week', 'w5', '{"label":"Dec 14","clicks":20}', 4),
    (c, 'search', 'band', 'b1', '["1–3", 2, 1]', 0),
    (c, 'search', 'band', 'b2', '["4–10", 5, -2]', 1),
    (c, 'search', 'serp', 's1', '{"id":"s1","pos":1,"domain":"ironclad.com","title":"x","words":2100,"dr":70,"score":88,"type":"Guide"}', 0),
    (c, 'search', 'cannibal', 'cn1', '{"id":"cn1","kw":"nda template","a":"/a","b":"/b","pos":"7 · 12"}', 0);
  insert into company_state (company_id, key, doc, version) values (c::text, 'search',
    '{"setup":"done","pages":[{"id":"pg1","title":"One","research":{"x":1},"results":[1],"versions":[1,2,3],"log":[1,2,3,4,5,6,7]},{"id":"pg2","title":"Two","versions":[9],"log":[]}],"cadence":2,"extra":{"a":1}}', 5)
    on conflict (company_id, key) do update set doc = excluded.doc, version = excluded.version;
  insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, secondary_action, source) values
    (c, 'review:pl3', 'search', 'needs', 'Review the draft: Clause library guide', '4 words · ready for you', '{"label":"Approve"}', '{"label":"Open"}', 'plan:pl3'),
    (c, 'review:pl4', 'search', 'done', 'Review the draft: Approval workflows', 'Approved', null, null, 'plan:pl4');
end $$;
delete from wh.competitors where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from wh.records where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from company_state where company_id in (select id::text from workspaces where name in ('Act A', 'Act B'));
select pg_temp.seed_search('Act A');
select pg_temp.seed_search('Act B');
