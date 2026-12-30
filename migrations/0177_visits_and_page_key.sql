-- Microsoft Clarity's visits join the final tables, and one page is one page everywhere.
-- Search Console and Clarity give a page's whole address, Google Analytics only its path: `url_path` is the same for
-- all of them (no site, no "?…", no "/" at the end), so a page's searches, visits and problems join on it.
create or replace function wh_mart.page_path(u text) returns text language sql immutable as $$
  select case when u is null or btrim(u) = '' then null
              when p in ('', '/') then '/' else coalesce(nullif(rtrim(p, '/'), ''), '/') end
    from (select split_part(split_part(regexp_replace(btrim(u), '^[a-zA-Z][a-zA-Z0-9+.-]*://[^/?#]*', ''), '?', 1), '#', 1) as p) x
$$;

-- ---- staging ----
create or replace view wh_stg.stg_gtme_clarity__visit as
select r.company_id, 'gtme.clarity' as source_relation, coalesce(s.cursor->>'project', '') as project_id, r.external_id as visit_id,
       (r.data->>'at')::timestamptz as started_at, (r.data->>'minutes')::numeric as minutes, (r.data->>'active_minutes')::numeric as active_minutes,
       (r.data->>'pages')::numeric::int as pages_seen, (r.data->>'clicks')::numeric::int as clicks, r.data->>'link' as recording_url,
       coalesce(r.data->'path', '[]'::jsonb) as pages, r.synced_at as _extracted_at
  from wh.raw r left join wh.sources s on s.company_id = r.company_id and s.source = r.source
 where r.source = 'clarity' and r.object = 'visit';

create or replace view wh_stg.stg_gtme_clarity__daily as
select m.company_id, m.day as date_day, 'gtme.clarity' as source_relation, coalesce(s.cursor->>'project', '') as project_id, m.dims->>'page' as page_url,
       (sum(m.value) filter (where m.metric = 'sessions'))::bigint as sessions,
       (sum(m.value) filter (where m.metric = 'dead_clicks'))::bigint as dead_clicks,
       (sum(m.value) filter (where m.metric = 'rage_clicks'))::bigint as rage_clicks
  from wh.metrics_daily m left join wh.sources s on s.company_id = m.company_id and s.source = m.source
 where m.source = 'clarity' group by 1, 2, 3, 4, 5;

-- ---- final ----
create or replace view wh_mart.fct_visit_page with (security_barrier = true) as
select v.company_id, v.visit_id, v.started_at, p.n::int as page_number, p.x->>'page' as page_url, wh_mart.page_path(p.x->>'page') as url_path,
       (p.x->>'seconds')::numeric::int as seconds, (p.x->>'dead')::int as dead_clicks, (p.x->>'rage')::int as rage_clicks,
       (p.x->>'back')::int as quick_backs, (p.x->>'errors')::int as errors,
       (select string_agg(t, '; ') from jsonb_array_elements_text(p.x->'stuck') t) as stuck_on, v.recording_url, now() as _loaded_at
  from wh_stg.stg_gtme_clarity__visit v cross join lateral jsonb_array_elements(v.pages) with ordinality p(x, n)
 where wh_mart.wall(v.company_id);

create or replace view wh_mart.fct_visit with (security_barrier = true) as
select v.company_id, v.source_relation, v.visit_id, v.started_at, v.minutes, v.active_minutes, v.pages_seen, v.clicks,
       wh_mart.page_path(v.pages->0->>'page') as first_page_path, wh_mart.page_path(v.pages->-1->>'page') as last_page_path,
       (select coalesce(sum((x->>'dead')::int), 0)::int from jsonb_array_elements(v.pages) x) as dead_clicks,
       (select coalesce(sum((x->>'rage')::int), 0)::int from jsonb_array_elements(v.pages) x) as rage_clicks,
       (select coalesce(sum((x->>'back')::int), 0)::int from jsonb_array_elements(v.pages) x) as quick_backs,
       (select coalesce(sum((x->>'errors')::int), 0)::int from jsonb_array_elements(v.pages) x) as errors,
       v.recording_url, now() as _loaded_at
  from wh_stg.stg_gtme_clarity__visit v where wh_mart.wall(v.company_id);

create or replace view wh_mart.fct_page_problems_daily with (security_barrier = true) as
select d.company_id, d.source_relation, d.date_day, d.page_url, wh_mart.page_path(d.page_url) as url_path, d.page_url is null as is_whole_site,
       d.sessions, d.dead_clicks, d.rage_clicks, now() as _loaded_at
  from wh_stg.stg_gtme_clarity__daily d where wh_mart.wall(d.company_id);

-- The page key on the tables that were there (as they were, with one more column).
create or replace view wh_mart.fct_search_page_daily with (security_barrier = true) as
select s.company_id, s.source_relation, s.search_engine, s.site_url, s.page_url, s.date_day,
       case s.search_engine when 'bing' then 'week' else 'day' end as period, s.clicks, s.impressions,
       (coalesce(s.position, 0) * s.impressions)::numeric(18,4) as position_sum, s.position as avg_position,
       case when s.impressions > 0 then round(s.clicks::numeric / s.impressions, 4) end as ctr, now() as _loaded_at,
       wh_mart.page_path(s.page_url) as url_path
  from wh_stg.stg_gtme_search__daily s where s.page_url is not null and s.query is null and wh_mart.wall(s.company_id);

create or replace view wh_mart.fct_search_query_daily with (security_barrier = true) as
select s.company_id, s.source_relation, s.search_engine, s.site_url, coalesce(s.page_url, '') as page_url, s.query, s.date_day,
       case when s.search_engine = 'bing' or s.date_day < current_date - 90 then 'week' else 'day' end as period, s.clicks, s.impressions,
       (coalesce(s.position, 0) * s.impressions)::numeric(18,4) as position_sum, s.position as avg_position,
       case when s.impressions > 0 then round(s.clicks::numeric / s.impressions, 4) end as ctr, now() as _loaded_at,
       wh_mart.page_path(s.page_url) as url_path
  from wh_stg.stg_gtme_search__daily s where s.query is not null and wh_mart.wall(s.company_id);

create or replace view wh_mart.fct_web_page_daily with (security_barrier = true) as
select g.company_id, g.source_relation, g.property_id, g.date_day, g.landing_page, g.sessions, g.key_events, now() as _loaded_at,
       wh_mart.page_path(g.landing_page) as url_path
  from wh_stg.stg_gtme_google_analytics__daily g where g.landing_page is not null and wh_mart.wall(g.company_id);

-- Clarity by its name, and how far its visits go.
create or replace view wh_mart.dim_source with (security_barrier = true) as
select s.company_id, s.source,
       case s.source when 'search_console' then 'Google Search Console' when 'bing_webmaster' then 'Bing Webmaster Tools' when 'google_analytics' then 'Google Analytics'
         when 'google_ads' then 'Google Ads' when 'linkedin_ads' then 'LinkedIn Ads' when 'meta_ads' then 'Meta Ads' when 'hubspot' then 'HubSpot' when 'zoho_crm' then 'Zoho CRM'
         when 'salesforce' then 'Salesforce' when 'clarity' then 'Microsoft Clarity' else initcap(replace(s.source, '_', ' ')) end as source_name,
       s.status, s.enabled and s.status <> 'paused' as is_connected, s.last_sync_at, s.history_from,
       greatest((select max(m.day) from wh.metrics_daily m where m.company_id = s.company_id and m.source = s.source),
                case when s.source = 'clarity' then (select max((r.data->>'at')::timestamptz)::date from wh.raw r where r.company_id = s.company_id and r.source = 'clarity' and r.object = 'visit') end) as data_through,
       case when s.status = 'failing' then coalesce(left(s.last_error, 200), 'The last sync failed') end as last_error_plain,
       now() as _loaded_at
  from wh.sources s where wh_mart.wall(s.company_id);

do $$ begin
  grant select on wh_mart.fct_visit, wh_mart.fct_visit_page, wh_mart.fct_page_problems_daily to wh_reader;
  grant execute on function wh_mart.page_path(text) to wh_reader;
exception when undefined_object then null; end $$;
