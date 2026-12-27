-- Two identical companies for Settings › Where data comes from (step 5): "Act A" (pressed through the app)
-- and "Act B" (through Rust). Each has an owner, an editor and a viewer, a data key and a Firecrawl key saved in plain
-- text from before sealing (both sides seal them again on first read), and nothing picked yet.
create or replace function pg_temp.seed_sources(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editor-src@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer-src@example.com', 'Vera Viewer') on conflict (email) do update set name = excluded.name returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
  insert into client_secrets (workspace_id, name, value) values
    (c, 'key:treg', 'tk_plain_from_before'),
    (c, 'key:firecrawl', 'fc-plain-key-123'),
    (c, 'source:seo', 'firecrawl');
end $$;
-- Rows other groups leave on the shared Act A/B: their delete triggers write area_versions for a company being deleted.
delete from wh.competitors where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from wh.records where company_id in (select id from workspaces where name in ('Act A', 'Act B'));
delete from review_asks where workspace_id in (select id from workspaces where name in ('Act A', 'Act B'));
select pg_temp.seed_sources('Act A');
select pg_temp.seed_sources('Act B');
