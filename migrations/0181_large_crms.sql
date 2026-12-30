-- A CRM can hold a million records: its deals and the last 3 months come in first, and a large rest only when the
-- person wants it ('all') or never ('recent'). And its companies, people and leads can be asked about, like any other tool's records.

alter table wh.sources add column if not exists older text check (older in ('all', 'recent'));

create or replace view wh_mart.fct_tool_record with (security_barrier = true) as
select r.company_id, r.source, s.tool_name,
       r.object as record_type, r.external_id as record_id,
       case when s.app then r.data->>'name'
            when r.source = 'hubspot' and r.object = 'company' then r.data->'properties'->>'name'
            when r.source = 'hubspot' then nullif(concat_ws(' ', r.data->'properties'->>'firstname', r.data->'properties'->>'lastname'), '')
            when r.object = 'account' then coalesce(r.data->>'Name', r.data->>'Account_Name')
            else nullif(concat_ws(' ', coalesce(r.data->>'FirstName', r.data->>'First_Name'), coalesce(r.data->>'LastName', r.data->>'Last_Name')), '') end as record_name,
       r.data->>'url' as url,
       case when s.app then (r.data->>'made')::timestamptz
            else coalesce(r.data->'properties'->>'createdate', r.data->>'CreatedDate', r.data->>'Created_Time')::timestamptz end as created_at,
       case when s.app then (r.data->>'changed')::timestamptz
            else coalesce(r.data->'properties'->>'lastmodifieddate', r.data->'properties'->>'hs_lastmodifieddate', r.data->>'SystemModstamp', r.data->>'Modified_Time')::timestamptz end as updated_at,
       case when s.app then r.data->'record' when r.source = 'hubspot' then r.data->'properties' else r.data end as fields,
       coalesce(s.capped ? r.object, false) or s.loading as is_partial,
       r.synced_at as read_at, now() as _loaded_at
  from (select x.company_id, x.source, x.source like 'app:%' as app, x.cursor->'capped' as capped,
               x.source not like 'app:%' and (x.status in ('new', 'loading_history') or x.cursor ? 'rest') as loading,
               case x.source when 'hubspot' then 'HubSpot' when 'zoho_crm' then 'Zoho CRM' when 'salesforce' then 'Salesforce'
                 else coalesce((select a.name from pipeline.added_tools a where a.company_id = x.company_id and a.transport = 'app' and 'app:' || (a.args->>0) = x.source limit 1),
                               initcap(replace(substr(x.source, 5), '_', ' '))) end as tool_name
          from wh.sources x where wh_mart.wall(x.company_id) and (x.source like 'app:%' or x.source in ('hubspot', 'zoho_crm', 'salesforce'))) s
  join wh.raw r on r.company_id = s.company_id and r.source = s.source
 -- Their deals are in wh.deals.
 where s.app or r.object in ('company', 'account', 'contact', 'lead');

do $$ begin
  grant select on wh_mart.fct_tool_record to wh_reader;
exception when undefined_object then null; end $$;
