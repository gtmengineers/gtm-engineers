-- Every connected tool is kept: records of any tool, whatever they are, each with its own fields; what an agent read
-- live is kept too and updated like the rest. And how many Composio calls all of this uses.

create table if not exists wh.saved_reads (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  source text not null,                               -- app:<tool>
  action text not null,
  args jsonb not null default '{}',
  args_hash text not null,
  used_at timestamptz not null default now(),         -- the last time somebody asked it
  again boolean,                                      -- read again with each update? never one that costs money each time
  primary key (company_id, source, action, args_hash)
);

create table if not exists composio_calls (
  company_id uuid not null references workspaces on delete cascade,
  day date not null,
  calls int not null default 0,
  primary key (company_id, day)
);
alter table wh.sync_runs add column if not exists calls int;

create view wh_mart.fct_tool_record with (security_barrier = true) as
select r.company_id, r.source,
       coalesce((select a.name from pipeline.added_tools a where a.company_id = r.company_id and a.transport = 'app' and 'app:' || (a.args->>0) = r.source limit 1),
                initcap(replace(substr(r.source, 5), '_', ' '))) as tool_name,
       r.object as record_type, r.external_id as record_id, r.data->>'name' as record_name, r.data->>'url' as url,
       (r.data->>'made')::timestamptz as created_at, (r.data->>'changed')::timestamptz as updated_at, r.data->'record' as fields,
       coalesce((select s.cursor->'capped' ? r.object from wh.sources s where s.company_id = r.company_id and s.source = r.source), false) as is_partial,
       r.synced_at as read_at, now() as _loaded_at
  from wh.raw r where r.source like 'app:%' and wh_mart.wall(r.company_id);

create or replace view wh_mart.dim_source with (security_barrier = true) as
select s.company_id, s.source,
       case s.source when 'search_console' then 'Google Search Console' when 'bing_webmaster' then 'Bing Webmaster Tools' when 'google_analytics' then 'Google Analytics'
         when 'google_ads' then 'Google Ads' when 'linkedin_ads' then 'LinkedIn Ads' when 'meta_ads' then 'Meta Ads' when 'hubspot' then 'HubSpot' when 'zoho_crm' then 'Zoho CRM'
         when 'salesforce' then 'Salesforce' when 'clarity' then 'Microsoft Clarity'
         else coalesce((select a.name from pipeline.added_tools a where a.company_id = s.company_id and a.transport = 'app' and 'app:' || (a.args->>0) = s.source limit 1),
                       initcap(replace(regexp_replace(s.source, '^app:', ''), '_', ' '))) end as source_name,
       s.status, s.enabled and s.status <> 'paused' as is_connected, s.last_sync_at, s.history_from,
       greatest((select max(m.day) from wh.metrics_daily m where m.company_id = s.company_id and m.source = s.source),
                case when s.source = 'clarity' then (select max((r.data->>'at')::timestamptz)::date from wh.raw r where r.company_id = s.company_id and r.source = 'clarity' and r.object = 'visit') end) as data_through,
       case when s.status = 'failing' then coalesce(left(s.last_error, 200), 'The last sync failed') end as last_error_plain,
       now() as _loaded_at
  from wh.sources s where wh_mart.wall(s.company_id);

do $$ begin
  grant select on wh_mart.fct_tool_record, wh_mart.dim_source to wh_reader;
exception when undefined_object then null; end $$;
