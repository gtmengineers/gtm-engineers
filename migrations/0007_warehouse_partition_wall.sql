-- 0007_warehouse_partition_wall.sql: the company wall on the warehouse's monthly tables.
-- wh.metrics_daily and wh.events are split into monthly tables (metrics_daily_2026_11, …). The wall (row-level
-- security, policy company_only) was only on the parent tables, and Postgres doesn't carry it down: a query naming a
-- monthly table directly skipped it. Nothing did that until now, but the customer's AI can write its own queries
-- (warehouse_query), so every monthly table gets the wall switched on with no policy for wh_reader: read directly it
-- shows nothing; read through the parent, the parent's company_only policy applies as before.
do $$ declare r record; begin
  for r in select c.relname from pg_inherits i join pg_class c on c.oid = i.inhrelid join pg_class p on p.oid = i.inhparent
           join pg_namespace n on n.oid = p.relnamespace
           where n.nspname = 'wh' and p.relname in ('metrics_daily', 'events') loop
    execute format('alter table wh.%I enable row level security', r.relname);
  end loop;
end $$;

-- New monthly tables get the same.
create or replace function wh.ensure_partitions(back_months int default 25, ahead_months int default 3) returns int language plpgsql as $$
declare m date; n int := 0; nm text;
begin
  for m in select generate_series(date_trunc('month', now()) - make_interval(months => back_months), date_trunc('month', now()) + make_interval(months => ahead_months), interval '1 month')::date loop
    nm := to_char(m, 'YYYY_MM');
    if to_regclass('wh.metrics_daily_' || nm) is null then
      execute format('create table wh.%I partition of wh.metrics_daily for values from (%L) to (%L)', 'metrics_daily_' || nm, m, (m + interval '1 month')::date);
      execute format('create index on wh.%I (company_id, source, metric, day)', 'metrics_daily_' || nm);
      execute format('alter table wh.%I enable row level security', 'metrics_daily_' || nm); n := n + 1;
    end if;
    if to_regclass('wh.events_' || nm) is null then
      execute format('create table wh.%I partition of wh.events for values from (%L) to (%L)', 'events_' || nm, m, (m + interval '1 month')::date);
      execute format('create index on wh.%I (company_id, kind, at)', 'events_' || nm);
      execute format('create index on wh.%I (company_id, account_id) where account_id is not null', 'events_' || nm);
      execute format('alter table wh.%I enable row level security', 'events_' || nm); n := n + 1;
    end if;
  end loop;
  return n;
end $$;
