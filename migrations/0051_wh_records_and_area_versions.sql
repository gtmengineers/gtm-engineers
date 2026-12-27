-- 0043_wh_records_and_area_versions.sql: the warehouse rows behind each agent's views, one version
-- per company and area for the cheap "anything new?" check, and the "changed" signal for every view a row feeds.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
--   wh.records               one row per record a job wrote: company, area (search, chief, outbound…), kind (tracked,
--                            prompt, audit, plan, comp_keyword…), key, and the record itself (doc). Kinds are the record
--                            shapes the view builders read (lib/views/*), so the demo and the live app count the same way.
--   wh_mart.records          what the endpoints read (the wall, as 0032).
--   wh_mart.area_versions    one row per company and area; bumps on every write to that area's records (and, for
--                            search, to wh.competitors). Views answer "same" from it without reading their rows.
--   wh_mart.kind_views       which views, lists and item pages each kind feeds: the trigger signals exactly those.
create table if not exists wh.records (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  area text not null,
  kind text not null,
  key text not null,
  doc jsonb not null,
  sort int not null default 0,
  updated_at timestamptz not null default now(),
  primary key (company_id, kind, key)
);
create index if not exists records_company_kind_sort on wh.records (company_id, kind, sort, key);
create index if not exists records_company_area on wh.records (company_id, area);
alter table wh.records enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh' and tablename = 'records' and policyname = 'company_only') then
    create policy company_only on wh.records for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
end $$;

create or replace view wh_mart.records as
select r.company_id, r.area, r.kind, r.key, r.doc, r.sort, r.updated_at from wh.records r where wh_mart.wall(r.company_id);

create table if not exists wh_mart.area_versions (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  area text not null,
  version bigint not null default 0,
  updated_at timestamptz not null default now(),
  primary key (company_id, area)
);
alter table wh_mart.area_versions enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh_mart' and tablename = 'area_versions' and policyname = 'company_only') then
    create policy company_only on wh_mart.area_versions for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
end $$;

create table if not exists wh_mart.kind_views (
  kind text primary key,
  views text[] not null default '{}',
  lists text[] not null default '{}',
  things text[] not null default '{}'
);
insert into wh_mart.kind_views (kind, views, lists, things) values
  ('comp_keyword', '{}', '{search.compRankings}', '{search.competitor}'),
  ('comp_page', '{}', '{}', '{search.competitor}'),
  ('comp_link', '{}', '{}', '{search.competitor}'),
  ('comp_structure', '{}', '{}', '{search.competitor}'),
  ('comp_ad', '{}', '{}', '{search.competitor}'),
  ('comp_change', '{search.competitors}', '{}', '{search.competitor}'),
  ('prompt', '{search.ai,search.competitors}', '{search.prompts}', '{search.prompt,search.competitor}'),
  ('answer', '{}', '{}', '{search.prompt}'),
  ('fanout', '{search.ai}', '{search.prompts}', '{search.prompt}'),
  ('named_week', '{search.ai}', '{}', '{}'),
  ('tracked', '{search.rankings}', '{search.tracked}', '{}'),
  ('kw_research', '{search.rankings}', '{search.tracked}', '{}'),
  ('clicks_week', '{search.rankings}', '{}', '{}'),
  ('gsc_query', '{search.rankingsDetail}', '{}', '{}'),
  ('gsc_page', '{search.rankingsDetail}', '{}', '{}'),
  ('band', '{search.rankingsDetail}', '{}', '{}'),
  ('audit', '{search.pages}', '{search.audit}', '{}'),
  ('plan', '{search.plan,frame.work}', '{}', '{}'),
  ('setting', '{search.rankingsDetail,search.ai,search.pages}', '{search.prompts}', '{}')
on conflict (kind) do update set views = excluded.views, lists = excluded.lists, things = excluded.things;

create or replace function wh_mart.bump_area(cid uuid, a text) returns bigint language sql as $$
  insert into wh_mart.area_versions as v (company_id, area, version) values (cid, a, 1)
  on conflict (company_id, area) do update set version = v.version + 1, updated_at = now()
  returning version
$$;

-- Transition tables per event (one event each); insert and delete see an empty other side.
create or replace function wh.records_changed_ins() returns trigger language plpgsql as $$
declare r record; v bigint;
begin
  for r in select company_id, area, array_agg(distinct kind) as kinds from new_rows group by company_id, area loop
    v := wh_mart.bump_area(r.company_id, r.area);
    perform pg_notify('gtm_changed', json_build_object('company', r.company_id, 'version', v,
      'views', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.views) x where k.kind = any(r.kinds)),
      'lists', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.lists) x where k.kind = any(r.kinds)),
      'things', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.things) x where k.kind = any(r.kinds)))::text);
  end loop;
  return null;
end $$;
create or replace function wh.records_changed_del() returns trigger language plpgsql as $$
declare r record; v bigint;
begin
  for r in select company_id, area, array_agg(distinct kind) as kinds from old_rows group by company_id, area loop
    v := wh_mart.bump_area(r.company_id, r.area);
    perform pg_notify('gtm_changed', json_build_object('company', r.company_id, 'version', v,
      'views', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.views) x where k.kind = any(r.kinds)),
      'lists', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.lists) x where k.kind = any(r.kinds)),
      'things', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.things) x where k.kind = any(r.kinds)))::text);
  end loop;
  return null;
end $$;
drop trigger if exists records_changed_ins on wh.records;
drop trigger if exists records_changed_upd on wh.records;
drop trigger if exists records_changed_del on wh.records;
create trigger records_changed_ins after insert on wh.records referencing new table as new_rows for each statement execute function wh.records_changed_ins();
create trigger records_changed_upd after update on wh.records referencing new table as new_rows for each statement execute function wh.records_changed_ins();
create trigger records_changed_del after delete on wh.records referencing old table as old_rows for each statement execute function wh.records_changed_del();

-- Competitors feed Search's views too: their writes bump the search version (the 0040 signal already names the views).
create or replace function wh.competitors_bump_search() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from new_rows loop perform wh_mart.bump_area(r.company_id, 'search'); end loop;
  return null;
end $$;
drop trigger if exists competitors_bump_search_ins on wh.competitors;
drop trigger if exists competitors_bump_search_upd on wh.competitors;
create trigger competitors_bump_search_ins after insert on wh.competitors referencing new table as new_rows for each statement execute function wh.competitors_bump_search();
create trigger competitors_bump_search_upd after update on wh.competitors referencing new table as new_rows for each statement execute function wh.competitors_bump_search();

do $$ begin
  grant select on wh.records to wh_reader;
  grant select on wh_mart.records, wh_mart.area_versions, wh_mart.kind_views to wh_reader;
exception when others then null; end $$;
