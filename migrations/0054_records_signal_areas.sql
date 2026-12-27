-- 0046_records_signal_areas.sql: records of kinds not listed in wh_mart.kind_views (the areas served by their builders
-- as a whole: outbound, abm, linkedin, newsletter, creatives, pr, ads) signal their whole area; the live channel turns
-- an area into its views, item pages and lists (app/api/live). Search's kinds keep their exact views.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create or replace function wh.records_signal(cid uuid, a text, kinds text[]) returns void language plpgsql as $$
declare v bigint;
begin
  v := wh_mart.bump_area(cid, a);
  perform pg_notify('gtm_changed', json_build_object('company', cid, 'version', v,
    'views', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.views) x where k.kind = any(kinds)),
    'lists', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.lists) x where k.kind = any(kinds)),
    'things', (select coalesce(array_agg(distinct x), '{}') from wh_mart.kind_views k, unnest(k.things) x where k.kind = any(kinds)),
    'areas', case when exists (select 1 from unnest(kinds) k where k not in (select kind from wh_mart.kind_views)) then array[a] else '{}'::text[] end)::text);
end $$;
create or replace function wh.records_changed_ins() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select company_id, area, array_agg(distinct kind) as kinds from new_rows group by company_id, area loop perform wh.records_signal(r.company_id, r.area, r.kinds); end loop;
  return null;
end $$;
create or replace function wh.records_changed_del() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select company_id, area, array_agg(distinct kind) as kinds from old_rows group by company_id, area loop perform wh.records_signal(r.company_id, r.area, r.kinds); end loop;
  return null;
end $$;
