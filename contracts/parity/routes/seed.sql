-- Two identical companies for the changed-routes check: "Act A" (pressed through the app) and "Act B" (through Rust).
create or replace function pg_temp.seedr(nm text) returns void language plpgsql as $$
declare c uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  -- Warehouse rows first: their delete triggers write area_versions and competitors_summary, which a cascade from
  -- workspaces would refuse.
  delete from wh.competitors where company_id in (select id from workspaces where name = nm);
  delete from wh.records where company_id in (select id from workspaces where name = nm);
  delete from workspaces where name = nm;
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into users (email, name) values ('editor-r@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer-r@example.com', 'Vic Viewer') on conflict (email) do update set name = excluded.name returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer');
end $$;
select pg_temp.seedr('Act A');
select pg_temp.seedr('Act B');
