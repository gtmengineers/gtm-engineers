-- 0040_wh_competitors.sql: Search › Competitors on the warehouse: the watched competitors per company,
-- the one-row summary the view's focus line reads, and a "changed" signal when either moves.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
--   wh.competitors                 one row per competitor a company tracks (written by the competitor read job; seeded
--                                  locally by scripts/seed-competitors.ts). Same wall as the other wh tables.
--   wh_mart.competitors            what the endpoint reads (the wall through wh_mart.wall, as in 0032).
--   wh_mart.competitors_summary    one row per company: watched, total, gap total, failed, last read, and a version that
--                                  bumps on every change (the cheap "anything new?" check; C11).
-- Every write to wh.competitors refreshes that company's summary and sends pg_notify('gtm_changed', …) with the view key,
-- the new version and the competitors touched, so open pages refresh without polling.

create table if not exists wh.competitors (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  domain text not null,
  name text not null,
  watch boolean not null default true,
  dr int, traffic int, keywords int, pages int, links int,
  gaps int not null default 0,                       -- keywords they rank for that the company doesn't
  ads int not null default 0,                        -- ads running
  ai_named int not null default 0,                   -- AI answers that name them, of `prompts`
  prompts int not null default 0,
  new_pages int not null default 0,                  -- new pages since the last read
  latest_change jsonb,                               -- { kind: new | changed | removed, title, when }
  read_at timestamptz,                               -- last read (success or not)
  failed boolean not null default false,             -- the last read failed
  sort smallint not null default 0,
  updated_at timestamptz not null default now(),
  primary key (company_id, domain)
);
create index if not exists competitors_company_sort on wh.competitors (company_id, sort, domain);

alter table wh.competitors enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh' and tablename = 'competitors' and policyname = 'company_only') then
    create policy company_only on wh.competitors for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
end $$;

create table if not exists wh_mart.competitors_summary (
  company_id uuid primary key references pipeline.workspaces on delete cascade,
  watched int not null default 0,
  total int not null default 0,
  gaps int not null default 0,                       -- sum of every competitor's gaps (the focus line)
  failed int not null default 0,                     -- competitors whose last read failed
  last_read_at timestamptz,                          -- the latest successful read
  version bigint not null default 0,
  updated_at timestamptz not null default now()
);
alter table wh_mart.competitors_summary enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh_mart' and tablename = 'competitors_summary' and policyname = 'company_only') then
    create policy company_only on wh_mart.competitors_summary for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
end $$;

create or replace view wh_mart.competitors as
select c.company_id, c.domain, c.name, c.watch, c.dr, c.traffic, c.keywords, c.pages, c.links, c.gaps, c.ads, c.ai_named,
       c.prompts, c.new_pages, c.latest_change, c.read_at, c.failed, c.sort, c.updated_at
  from wh.competitors c
 where wh_mart.wall(c.company_id);

-- One company's summary, worked out again from its rows; returns the new version.
create or replace function wh_mart.refresh_competitors_summary(cid uuid) returns bigint language plpgsql as $$
declare v bigint;
begin
  insert into wh_mart.competitors_summary as s (company_id, watched, total, gaps, failed, last_read_at, version, updated_at)
  select cid, count(*) filter (where c.watch), count(*), coalesce(sum(c.gaps), 0), count(*) filter (where c.failed),
         max(c.read_at) filter (where not c.failed), 1, now()
    from wh.competitors c where c.company_id = cid
  on conflict (company_id) do update set watched = excluded.watched, total = excluded.total, gaps = excluded.gaps,
         failed = excluded.failed, last_read_at = excluded.last_read_at, version = s.version + 1, updated_at = now()
  returning s.version into v;
  return v;
end $$;

-- After any write: refresh each touched company's summary once and signal it. NOTIFY is delivered on commit and
-- identical payloads in one transaction collapse. The payload holds keys only (limit 8,000 bytes): over 50 competitors
-- touched at once, `ids` is null and the client refreshes every competitor page it has open.
create or replace function wh.competitors_changed() returns trigger language plpgsql as $$
declare r record; v bigint;
begin
  if tg_op = 'INSERT' then
    for r in select company_id, array_agg(distinct domain) as domains from new_rows group by company_id loop
      v := wh_mart.refresh_competitors_summary(r.company_id);
      perform pg_notify('gtm_changed', json_build_object('company', r.company_id, 'view', 'search.competitors', 'version', v, 'thing', 'search.competitor', 'ids', case when cardinality(r.domains) <= 50 then r.domains end)::text);
    end loop;
  elsif tg_op = 'DELETE' then
    for r in select company_id, array_agg(distinct domain) as domains from old_rows group by company_id loop
      v := wh_mart.refresh_competitors_summary(r.company_id);
      perform pg_notify('gtm_changed', json_build_object('company', r.company_id, 'view', 'search.competitors', 'version', v, 'thing', 'search.competitor', 'ids', case when cardinality(r.domains) <= 50 then r.domains end)::text);
    end loop;
  else
    for r in select company_id, array_agg(distinct domain) as domains from (select company_id, domain from new_rows union select company_id, domain from old_rows) x group by company_id loop
      v := wh_mart.refresh_competitors_summary(r.company_id);
      perform pg_notify('gtm_changed', json_build_object('company', r.company_id, 'view', 'search.competitors', 'version', v, 'thing', 'search.competitor', 'ids', case when cardinality(r.domains) <= 50 then r.domains end)::text);
    end loop;
  end if;
  return null;
end $$;

drop trigger if exists competitors_changed_ins on wh.competitors;
drop trigger if exists competitors_changed_upd on wh.competitors;
drop trigger if exists competitors_changed_del on wh.competitors;
create trigger competitors_changed_ins after insert on wh.competitors referencing new table as new_rows for each statement execute function wh.competitors_changed();
create trigger competitors_changed_upd after update on wh.competitors referencing old table as old_rows new table as new_rows for each statement execute function wh.competitors_changed();
create trigger competitors_changed_del after delete on wh.competitors referencing old table as old_rows for each statement execute function wh.competitors_changed();

do $$ begin
  grant select on wh.competitors to wh_reader;
  grant select on wh_mart.competitors, wh_mart.competitors_summary to wh_reader;
  grant execute on function wh_mart.wall(uuid) to wh_reader;
exception when others then null; end $$;
