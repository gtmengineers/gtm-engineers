-- Two identical companies for the Ads / Creatives routes check: "Act A" (pressed through the app) and "Act B" (through
-- Rust). Each has a company name for Protect my brand name (no site, so a brand plan stops before any paid call), one
-- keyword plan with two ad groups and their draft pages, and one approved picture in Creatives.
create or replace function pg_temp.seedads(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  -- The last run's company is set aside, not deleted: other groups' rows on it fire warehouse triggers that need it.
  update workspaces set name = nm || ' (old ' || id::text || ')' where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editor-r@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer-r@example.com', 'Vic Viewer') on conflict (email) do update set name = excluded.name returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into company_state (company_id, key, doc) values
    (c, 'search', '{"context": {"company": "Actco"}}'::jsonb),
    (c, 'gtm', jsonb_build_object('creatives', jsonb_build_object('made', jsonb_build_array(
      jsonb_build_object('key', 'ads/' || c::text || '/ok.jpg', 'state', 'approved'),
      jsonb_build_object('key', 'ads/' || c::text || '/draft.jpg', 'state', 'draft')))))
    on conflict (company_id, key) do update set doc = excluded.doc;
  insert into ads_keyword_plans (id, company_id, state, step, inputs, result, created_by) values (gen_random_uuid(), c::text, 'ready', null,
    '{"site": "act.example", "competitors": [], "seeds": ["contract software"], "country": "United States", "location": 2840, "lang": "en", "sells": ""}'::jsonb,
    '{"keywords": [], "campaigns": [{"name": "Core", "rung": "core", "adGroups": [
        {"name": "Contract software", "promise": "Sign contracts faster", "keywords": ["contract software", "clm tool"], "landing": "", "needsPage": ""},
        {"name": "Contract review", "promise": "Review in minutes", "keywords": ["contract review"], "landing": "https://act.example/review", "needsPage": ""}]}],
      "negatives": [{"text": "jobs", "match": "phrase", "level": "account", "why": "job seekers"}], "unplaced": [], "spent": [], "grouped": "ai", "decided": {},
      "pages": {"Contract software": {"id": "lp_seedpage01", "url": "", "status": "draft"}, "Contract review": {"id": "lp_seedpage02", "url": "", "status": "draft"}}}'::jsonb,
    o::text);
end $$;
select pg_temp.seedads('Act A');
select pg_temp.seedads('Act B');
