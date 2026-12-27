-- 0032_wh_models.sql: the standard shelves on top of today's raw `wh` tables.
--   wh_stg  staging: one view per loader + source object, renamed to the standard columns (the common ad_reporting names,
--           Google's names for Search Console / GA4), long metrics pivoted to wide. No joins, no grain change.
--   wh_mart final: the dim_ / fct_ / agg_ tables agents read, plus the shared market models over
--           the keyword and ad tables.
-- They are views, created here (changes only through migrations), so they are always as fresh as the raw rows
-- and need no build job. dbt-core can take over the same names later without readers changing.
-- Seeds (dim_date, dim_channel, seed_event_catalog) and the FX table are real tables. The company wall: every view with
-- company_id filters through wh_mart.wall(company_id): the app's own account sees all rows, wh_reader (agents, Ask AI)
-- only the company set for the session (app.company_id), as the raw tables' row-level security does.
create schema if not exists wh_stg;
create schema if not exists wh_mart;

-- The wall. Views run with their owner's rights (so they can read pipeline.entities, which wh_reader can't), and
-- current_user stays the caller's role inside a view, so this decides per caller.
create or replace function wh_mart.wall(row_company uuid) returns boolean language sql stable as $$
  select current_user <> 'wh_reader' or row_company = nullif(current_setting('app.company_id', true), '')::uuid
$$;
create or replace function wh_mart.wall_text(row_company text) returns boolean language sql stable as $$
  select current_user <> 'wh_reader' or row_company = nullif(current_setting('app.company_id', true), '')
$$;

-- ---- seeds -----------------------------------------------------------------------------------------------------------
create table if not exists wh_mart.dim_date (
  date_day date primary key,
  day_of_week smallint not null, day_name text not null, is_weekend boolean not null,
  iso_week_start date not null, week_start_sunday date not null, month_start date not null, quarter_start date not null,
  year smallint not null, quarter smallint not null, month smallint not null
);
insert into wh_mart.dim_date
select d::date, extract(isodow from d)::smallint, trim(to_char(d, 'Day')), extract(isodow from d) in (6, 7),
       date_trunc('week', d)::date, (d::date - (extract(dow from d)::int)), date_trunc('month', d)::date, date_trunc('quarter', d)::date,
       extract(year from d)::smallint, extract(quarter from d)::smallint, extract(month from d)::smallint
  from generate_series('2015-01-01'::date, '2035-12-31'::date, interval '1 day') d
on conflict (date_day) do nothing;

create table if not exists wh_mart.dim_channel (
  channel_id text primary key,
  channel_name text not null,
  channel_group text not null check (channel_group in ('earned', 'paid', 'owned', 'outbound', 'unknown')),
  ga4_groups text[] not null default '{}',          -- GA4 default channel groups mapped in
  sort smallint not null
);
insert into wh_mart.dim_channel (channel_id, channel_name, channel_group, ga4_groups, sort) values
  ('organic_search', 'Organic search', 'earned', '{Organic Search,Organic Shopping}', 1),
  ('ai_referral', 'AI assistants', 'earned', '{}', 2),
  ('paid_search', 'Paid search', 'paid', '{Paid Search,Paid Shopping,Cross-network}', 3),
  ('paid_social', 'Paid social', 'paid', '{Paid Social,Paid Video}', 4),
  ('display', 'Display', 'paid', '{Display,Paid Other}', 5),
  ('organic_social', 'Organic social', 'earned', '{Organic Social,Organic Video}', 6),
  ('email', 'Email (marketing)', 'owned', '{Email,SMS,Mobile Push Notifications}', 7),
  ('outbound', 'Outbound (sales sequences, LinkedIn DMs)', 'outbound', '{}', 8),
  ('abm', 'ABM (ads + direct mail to named accounts)', 'paid', '{}', 9),
  ('referral', 'Referral / partners', 'earned', '{Referral,Affiliates}', 10),
  ('events', 'Events and webinars', 'owned', '{}', 11),
  ('direct', 'Direct', 'unknown', '{Direct}', 12),
  ('other', 'Other', 'unknown', '{Audio,Unassigned}', 13),
  ('unattributed', 'No touch found', 'unknown', '{}', 14)
on conflict (channel_id) do update set channel_name = excluded.channel_name, channel_group = excluded.channel_group, ga4_groups = excluded.ga4_groups, sort = excluded.sort;

create table if not exists wh_mart.seed_event_catalog (
  event_name text primary key,
  segment_event text not null,
  event_type text not null check (event_type in ('track', 'page', 'identify')),
  is_touch boolean not null,
  written_by text not null
);
insert into wh_mart.seed_event_catalog values
  ('page_viewed', 'Page Viewed', 'page', true, 'site tag, GA4 later'),
  ('form_submitted', 'Form Submitted', 'track', true, 'site tag, HubSpot forms'),
  ('signed_up', 'Signed Up', 'track', true, 'site tag / product'),
  ('trial_started', 'Trial Started', 'track', true, 'product'),
  ('demo_requested', 'Demo Requested', 'track', true, 'form mapping'),
  ('meeting_booked', 'Meeting Booked', 'track', true, 'calendar, CRM meetings'),
  ('meeting_held', 'Meeting Held', 'track', true, 'CRM meetings'),
  ('email_sent', 'Email Sent', 'track', false, 'Outbound, Newsletter'),
  ('email_delivered', 'Email Delivered', 'track', false, 'sender'),
  ('email_opened', 'Email Opened', 'track', false, 'sender'),
  ('email_link_clicked', 'Email Link Clicked', 'track', true, 'sender'),
  ('email_replied', 'Email Replied', 'track', true, 'Outbound'),
  ('email_bounced', 'Email Bounced', 'track', false, 'sender'),
  ('unsubscribed', 'Unsubscribed', 'track', false, 'sender'),
  ('linkedin_connection_sent', 'LinkedIn Connection Sent', 'track', false, 'Outbound'),
  ('linkedin_connection_accepted', 'LinkedIn Connection Accepted', 'track', true, 'Outbound'),
  ('linkedin_message_replied', 'LinkedIn Message Replied', 'track', true, 'Outbound'),
  ('ad_engaged', 'Ad Engaged', 'track', true, 'ABM'),
  ('post_published', 'Post Published', 'track', false, 'Social'),
  ('direct_mail_delivered', 'Direct Mail Delivered', 'track', true, 'ABM mail'),
  ('account_identified', 'Account Identified', 'identify', true, 'site tag reveal'),
  ('deal_created', 'Deal Created', 'track', false, 'CRM'),
  ('deal_stage_changed', 'Deal Stage Changed', 'track', false, 'CRM'),
  ('deal_won', 'Deal Won', 'track', false, 'CRM'),
  ('deal_lost', 'Deal Lost', 'track', false, 'CRM'),
  ('other', 'Other', 'track', false, 'any kind not in this list')
on conflict (event_name) do update set segment_event = excluded.segment_event, event_type = excluded.event_type, is_touch = excluded.is_touch, written_by = excluded.written_by;

-- One currency's USD rate on one day (European Central Bank daily reference rates, loaded later; empty until then).
-- USD needs no row. A total in another currency without a rate stays null rather than being guessed.
create table if not exists wh_mart.dim_fx_rate (
  date_day date not null,
  currency_code char(3) not null,
  usd_per_unit numeric(18,8) not null check (usd_per_unit > 0),
  rate_source text not null default 'ecb',
  _loaded_at timestamptz not null default now(),
  primary key (date_day, currency_code)
);
-- The rate for a day: that day's, else the latest before it (weekends carry forward).
create or replace function wh_mart.usd_per_unit(cur text, d date) returns numeric language sql stable as $$
  select case when cur is null or upper(cur) = 'USD' then 1::numeric
              else (select usd_per_unit from wh_mart.dim_fx_rate where currency_code = upper(cur) and date_day <= d order by date_day desc limit 1) end
$$;

-- A GA4 default channel group, a source system or a "how did you hear about us" answer → our channel.
create or replace function wh_mart.channel_of(raw text) returns text language sql immutable as $$
  select case
    when raw is null or btrim(raw) = '' then null
    when lower(raw) ~ '(chatgpt|perplexity|claude\.ai|gemini|copilot|ai assistant)' then 'ai_referral'
    when lower(raw) in ('organic search', 'organic shopping', 'search_console', 'bing_webmaster') or lower(raw) ~ '\m(google|bing|search engine|seo)\M' and lower(raw) !~ 'ad' then 'organic_search'
    when lower(raw) in ('paid search', 'paid shopping', 'cross-network', 'google_ads', 'microsoft_ads') or lower(raw) ~ '(google ads|adwords|ppc)' then 'paid_search'
    when lower(raw) in ('paid social', 'paid video', 'linkedin_ads', 'meta_ads', 'facebook_ads') or lower(raw) ~ '(linkedin ad|facebook ad|meta ad|instagram ad)' then 'paid_social'
    when lower(raw) in ('display', 'paid other') then 'display'
    when lower(raw) in ('organic social', 'organic video', 'social', 'linkedin', 'x') or lower(raw) ~ '(linkedin|twitter|youtube|social)' then 'organic_social'
    when lower(raw) in ('email', 'sms', 'mobile push notifications', 'newsletter') or lower(raw) ~ 'newsletter' then 'email'
    when lower(raw) in ('outbound', 'smartlead', 'instantly') or lower(raw) ~ '(cold email|outbound|sales rep|sdr)' then 'outbound'
    when lower(raw) = 'abm' then 'abm'
    when lower(raw) in ('referral', 'affiliates') or lower(raw) ~ '(partner|friend|colleague|referr|word of mouth)' then 'referral'
    when lower(raw) ~ '(event|webinar|conference|meetup|summit)' then 'events'
    when lower(raw) = 'direct' then 'direct'
    else 'other' end
$$;

-- ---- staging (wh_stg) --------------------------------------------------------------------------------------------------
-- Ads: campaign-level numbers per day (Meta's ad-level ad_* rows stay out).
create or replace view wh_stg.stg_gtme_ads__campaign_daily as
select m.company_id, m.day as date_day,
       case m.source when 'meta_ads' then 'facebook_ads' else m.source end as platform,
       'gtme.' || m.source as source_relation,
       coalesce(m.dims->>'account', s.cursor->>'account', '') as account_id,
       coalesce(m.dims->>'campaign', '') as campaign_id,
       coalesce(sum(m.value) filter (where m.metric = 'clicks'), 0)::bigint as clicks,
       coalesce(sum(m.value) filter (where m.metric = 'impressions'), 0)::bigint as impressions,
       coalesce(sum(m.value) filter (where m.metric = 'spend'), 0)::numeric(18,2) as spend,
       coalesce(sum(m.value) filter (where m.metric = 'conversions'), 0)::numeric(18,2) as conversions,
       coalesce(sum(m.value) filter (where m.metric in ('conversion_value', 'conversions_value')), 0)::numeric(18,2) as conversions_value,
       (sum(m.value) filter (where m.metric = 'leads'))::bigint as leads,
       s.cursor->>'currency' as currency_code
  from wh.metrics_daily m left join wh.sources s on s.company_id = m.company_id and s.source = m.source
 where m.source in ('google_ads', 'linkedin_ads', 'meta_ads') and m.metric in ('clicks', 'impressions', 'spend', 'conversions', 'conversion_value', 'conversions_value', 'leads')
   and m.dims ? 'campaign'
 group by 1, 2, 3, 4, 5, 6, 13;

create or replace view wh_stg.stg_gtme_ads__campaign as
select r.company_id, case r.source when 'meta_ads' then 'facebook_ads' else r.source end as platform, r.external_id as campaign_id,
       r.data->>'name' as campaign_name, lower(coalesce(r.data->>'status', '')) as status_raw, r.data->>'channel' as objective,
       r.data->>'account' as account_id, r.data->>'account_name' as account_name, r.synced_at as _extracted_at
  from wh.raw r where r.source in ('google_ads', 'linkedin_ads', 'meta_ads') and r.object = 'campaign';

-- Search Console and Bing: site totals (no dims), pages (page), search terms (query, with page on Google).
create or replace view wh_stg.stg_gtme_search__daily as
select m.company_id, m.day as date_day, case m.source when 'search_console' then 'google' else 'bing' end as search_engine,
       'gtme.' || m.source as source_relation, coalesce(s.cursor->>'site', '') as site_url,
       m.dims->>'page' as page_url, m.dims->>'query' as query,
       coalesce(sum(m.value) filter (where m.metric = 'clicks'), 0)::bigint as clicks,
       coalesce(sum(m.value) filter (where m.metric = 'impressions'), 0)::bigint as impressions,
       (sum(m.value) filter (where m.metric = 'position'))::numeric(8,2) as position
  from wh.metrics_daily m left join wh.sources s on s.company_id = m.company_id and s.source = m.source
 where m.source in ('search_console', 'bing_webmaster') and m.metric in ('clicks', 'impressions', 'position')
 group by 1, 2, 3, 4, 5, 6, 7;

-- GA4: site totals, per default channel group (channel) and per landing page (page).
create or replace view wh_stg.stg_gtme_google_analytics__daily as
select m.company_id, m.day as date_day, 'gtme.google_analytics' as source_relation, coalesce(s.cursor->>'property', '') as property_id,
       m.dims->>'channel' as session_default_channel_group, m.dims->>'page' as landing_page,
       coalesce(sum(m.value) filter (where m.metric = 'sessions'), 0)::bigint as sessions,
       coalesce(sum(m.value) filter (where m.metric = 'engaged_sessions'), 0)::bigint as engaged_sessions,
       coalesce(sum(m.value) filter (where m.metric = 'new_users'), 0)::bigint as new_users,
       coalesce(sum(m.value) filter (where m.metric = 'users'), 0)::bigint as total_users,
       coalesce(sum(m.value) filter (where m.metric = 'key_events'), 0)::numeric(18,2) as key_events
  from wh.metrics_daily m left join wh.sources s on s.company_id = m.company_id and s.source = m.source
 where m.source = 'google_analytics'
 group by 1, 2, 3, 4, 5, 6;

-- CRM deals, with the CRM's own deal type when the raw object has it.
create or replace view wh_stg.stg_gtme_crm__deal as
select d.company_id, d.id as deal_id, d.source as source_system, 'gtme.' || d.source as source_relation, d.external_id as source_deal_id,
       d.name as deal_name, d.account_id, d.stage as stage_id, d.amount, upper(nullif(d.currency, '')) as currency_code,
       d.created_at, d.closed_at, d.won, d.heard_about as heard_about_raw, d.updated_at,
       coalesce(r.data->'properties'->>'dealtype', r.data->>'Type', r.data->>'type') as deal_type_raw,
       coalesce(r.data->'properties'->>'hs_analytics_source', r.data->>'Lead_Source', r.data->>'LeadSource') as lead_source_raw,
       coalesce(r.data->'properties'->>'pipeline', r.data->>'Pipeline') as pipeline_id,
       coalesce((r.data->'properties'->>'archived')::boolean, (r.data->>'archived')::boolean, false) as is_deleted
  from wh.deals d left join wh.raw r on r.company_id = d.company_id and r.source = d.source and r.object = 'deal' and r.external_id = d.external_id;

-- ---- final (wh_mart) -----------------------------------------------------------------------------------------------------
create or replace view wh_mart.dim_source as
select s.company_id, s.source,
       case s.source when 'search_console' then 'Google Search Console' when 'bing_webmaster' then 'Bing Webmaster Tools' when 'google_analytics' then 'Google Analytics'
         when 'google_ads' then 'Google Ads' when 'linkedin_ads' then 'LinkedIn Ads' when 'meta_ads' then 'Meta Ads' when 'hubspot' then 'HubSpot' when 'zoho_crm' then 'Zoho CRM'
         when 'salesforce' then 'Salesforce' else initcap(replace(s.source, '_', ' ')) end as source_name,
       s.status, s.enabled and s.status <> 'paused' as is_connected, s.last_sync_at, s.history_from,
       (select max(m.day) from wh.metrics_daily m where m.company_id = s.company_id and m.source = s.source) as data_through,
       case when s.status = 'failing' then coalesce(left(s.last_error, 200), 'The last sync failed') end as last_error_plain,
       now() as _loaded_at
  from wh.sources s where wh_mart.wall(s.company_id);

create or replace view wh_mart.dim_account as
select e.workspace_id as company_id, e.id as account_id, lower(regexp_replace(e.key, '^www\.', '')) as domain,
       coalesce(e.attrs->>'name', e.key) as account_name, e.attrs->>'industry' as industry,
       nullif(regexp_replace(coalesce(e.attrs->>'employees', e.attrs->>'employee_count', ''), '[^0-9]', '', 'g'), '')::int as employee_count,
       case when nullif(regexp_replace(coalesce(e.attrs->>'employees', e.attrs->>'employee_count', ''), '[^0-9]', '', 'g'), '') is null then 'unknown'
            else (select case when n <= 10 then '1-10' when n <= 50 then '11-50' when n <= 200 then '51-200' when n <= 500 then '201-500' when n <= 1000 then '501-1000' when n <= 5000 then '1001-5000' else '5001+' end
                    from (select regexp_replace(coalesce(e.attrs->>'employees', e.attrs->>'employee_count'), '[^0-9]', '', 'g')::bigint as n) x) end as employee_band,
       upper(nullif(e.attrs->>'country_code', ''))::char(2) as country_code, e.attrs->>'linkedin' as linkedin_company_url,
       case when exists (select 1 from wh.deals d where d.company_id = e.workspace_id and d.account_id = e.id and d.won) then 'customer'
            when exists (select 1 from wh.deals d where d.company_id = e.workspace_id and d.account_id = e.id and d.closed_at is null) then 'opportunity'
            else 'target' end as lifecycle_stage,
       exists (select 1 from wh.deals d where d.company_id = e.workspace_id and d.account_id = e.id and d.won) as is_customer,
       (select coalesce(jsonb_object_agg(i.source, i.external_id), '{}'::jsonb) from wh.identity i where i.company_id = e.workspace_id and i.entity_id = e.id) as crm_ids,
       e.updated_at, now() as _loaded_at
  from pipeline.entities e where e.kind = 'company' and wh_mart.wall(e.workspace_id);

create or replace view wh_mart.dim_person as
select e.workspace_id as company_id, e.id as person_id,
       (select a.id from pipeline.entities a where a.workspace_id = e.workspace_id and a.kind = 'company'
         and a.key = lower(coalesce(e.attrs->>'domain', split_part(e.attrs->>'email', '@', 2))) limit 1) as account_id,
       lower(e.attrs->>'email') as email, lower(nullif(split_part(coalesce(e.attrs->>'email', ''), '@', 2), '')) as email_domain,
       coalesce(e.attrs->>'name', e.attrs->>'full_name') as full_name, coalesce(e.attrs->>'title', e.attrs->>'job_title') as job_title,
       case when coalesce(e.attrs->>'title', '') ~* '\m(ceo|cto|cfo|cmo|coo|cro|chief|founder|president|owner)\M' then 'c_level'
            when coalesce(e.attrs->>'title', '') ~* '\m(vp|vice president|svp|evp)\M' then 'vp'
            when coalesce(e.attrs->>'title', '') ~* '\m(director|head of)\M' then 'director'
            when coalesce(e.attrs->>'title', '') ~* '\m(manager|lead)\M' then 'manager'
            when coalesce(e.attrs->>'title', '') = '' then 'unknown' else 'individual_contributor' end as seniority,
       case when e.key ~ '^[a-z0-9-]+$' then 'https://www.linkedin.com/in/' || e.key else e.attrs->>'linkedin' end as linkedin_url,
       (select coalesce(jsonb_object_agg(i.source, i.external_id), '{}'::jsonb) from wh.identity i where i.company_id = e.workspace_id and i.entity_id = e.id) as crm_ids,
       e.updated_at, now() as _loaded_at
  from pipeline.entities e where e.kind = 'person' and wh_mart.wall(e.workspace_id);

create or replace view wh_mart.dim_campaign as
with seen as (
  select distinct company_id, platform, account_id, campaign_id from wh_stg.stg_gtme_ads__campaign_daily
  union
  select company_id, platform, coalesce(account_id, ''), campaign_id from wh_stg.stg_gtme_ads__campaign
)
select s.company_id, s.platform || ':' || s.account_id || ':' || s.campaign_id as campaign_key, s.platform,
       s.account_id, c.account_name, s.campaign_id, coalesce(c.campaign_name, s.campaign_id) as campaign_name,
       case when c.status_raw in ('enabled', 'active') then 'active' when c.status_raw = 'paused' then 'paused'
            when c.status_raw in ('completed', 'ended', 'archived') then 'ended' when c.status_raw = 'draft' then 'draft'
            when c.status_raw = 'removed' then 'removed' else 'unknown' end as campaign_status,
       case when s.platform in ('google_ads', 'microsoft_ads') then 'paid_search' else 'paid_social' end as channel_id,
       c.objective, now() as _loaded_at
  from seen s
  left join lateral (select * from wh_stg.stg_gtme_ads__campaign c where c.company_id = s.company_id and c.platform = s.platform and c.campaign_id = s.campaign_id order by c._extracted_at desc limit 1) c on true
 where wh_mart.wall(s.company_id);

create or replace view wh_mart.dim_content as
select c.company_id, c.id as content_id,
       case c.kind when 'page' then 'page' when 'post' then 'social_post' when 'issue' then 'newsletter_issue' when 'email' then 'email' when 'ad' then 'ad_creative' else 'other' end as content_type,
       nullif(split_part(c.url, '?', 1), '') as url,
       nullif(substring(c.url from '^[a-z]+://([^/?#]+)'), '') as url_host,
       nullif(coalesce(substring(split_part(c.url, '?', 1) from '^[a-z]+://[^/]+(/.*)$'), case when c.url ~ '^[a-z]+://' then '/' end), '') as url_path,
       c.title,
       case when c.kind = 'post' then 'linkedin' when c.kind = 'issue' then 'newsletter' when c.kind = 'email' then 'email' when c.kind = 'page' then 'website' else 'other' end as platform,
       c.published_at, c.agent as created_by_agent, now() as _loaded_at
  from wh.content c where wh_mart.wall(c.company_id);

create or replace view wh_mart.fct_deal as
select d.company_id, d.deal_id, d.source_relation, d.source_system, d.source_deal_id, d.deal_name, d.account_id,
       d.pipeline_id, d.stage_id, d.stage_id as stage_name,
       case when d.won then 'won' when d.closed_at is not null then 'lost' else 'open' end as stage_category,
       d.closed_at is not null or d.won is not null as is_closed, coalesce(d.won, false) as is_won,
       case when lower(coalesce(d.deal_type_raw, '')) in ('newbusiness', 'new business', 'new_business', 'new') then 'new_business'
            when lower(coalesce(d.deal_type_raw, '')) ~ '(existing|expansion|upsell|cross)' then 'expansion'
            when lower(coalesce(d.deal_type_raw, '')) ~ 'renew' then 'renewal'
            when coalesce(d.deal_type_raw, '') = '' then 'new_business' else 'other' end as deal_type,
       lower(coalesce(d.deal_type_raw, '')) !~ '(existing|expansion|upsell|cross|renew)' as is_new_business,
       d.amount::numeric(18,2) as amount, coalesce(d.currency_code, 'USD')::char(3) as currency_code,
       (d.amount * wh_mart.usd_per_unit(d.currency_code, coalesce(d.closed_at, d.created_at)::date))::numeric(18,2) as amount_usd,
       d.created_at, d.closed_at, d.closed_at::date as close_date, d.lead_source_raw, d.heard_about_raw,
       wh_mart.channel_of(d.heard_about_raw) as heard_about_channel_id, d.is_deleted, d.updated_at, now() as _loaded_at
  from wh_stg.stg_gtme_crm__deal d where wh_mart.wall(d.company_id);

create or replace view wh_mart.fct_ad_daily as
select a.company_id, a.source_relation, a.date_day, a.platform, a.account_id, c.account_name, a.campaign_id, c.campaign_name,
       '_all'::text as ad_group_id, null::text as ad_group_name,
       a.platform || ':' || a.account_id || ':' || a.campaign_id as campaign_key,
       case when a.platform in ('google_ads', 'microsoft_ads') then 'paid_search' else 'paid_social' end as channel_id,
       coalesce(upper(a.currency_code), 'USD')::char(3) as currency_code,
       a.clicks, a.impressions, a.spend,
       (a.spend * wh_mart.usd_per_unit(a.currency_code, a.date_day))::numeric(18,2) as spend_usd,
       wh_mart.usd_per_unit(a.currency_code, a.date_day)::numeric(18,8) as fx_rate_to_usd,
       a.conversions, a.conversions_value, a.leads, now() as _loaded_at
  from wh_stg.stg_gtme_ads__campaign_daily a
  left join lateral (select c.campaign_name, c.account_name from wh_stg.stg_gtme_ads__campaign c where c.company_id = a.company_id and c.platform = a.platform and c.campaign_id = a.campaign_id order by c._extracted_at desc limit 1) c on true
 where wh_mart.wall(a.company_id);

create or replace view wh_mart.fct_search_daily as
select s.company_id, s.source_relation, s.search_engine, s.site_url, s.date_day, 'day'::text as period, s.clicks, s.impressions,
       (coalesce(s.position, 0) * s.impressions)::numeric(18,4) as position_sum, s.position as avg_position,
       case when s.impressions > 0 then round(s.clicks::numeric / s.impressions, 4) end as ctr, now() as _loaded_at
  from wh_stg.stg_gtme_search__daily s where s.page_url is null and s.query is null and wh_mart.wall(s.company_id);

create or replace view wh_mart.fct_search_page_daily as
select s.company_id, s.source_relation, s.search_engine, s.site_url, s.page_url, s.date_day,
       case s.search_engine when 'bing' then 'week' else 'day' end as period, s.clicks, s.impressions,
       (coalesce(s.position, 0) * s.impressions)::numeric(18,4) as position_sum, s.position as avg_position,
       case when s.impressions > 0 then round(s.clicks::numeric / s.impressions, 4) end as ctr, now() as _loaded_at
  from wh_stg.stg_gtme_search__daily s where s.page_url is not null and s.query is null and wh_mart.wall(s.company_id);

create or replace view wh_mart.fct_search_query_daily as
select s.company_id, s.source_relation, s.search_engine, s.site_url, coalesce(s.page_url, '') as page_url, s.query, s.date_day,
       case when s.search_engine = 'bing' or s.date_day < current_date - 90 then 'week' else 'day' end as period, s.clicks, s.impressions,
       (coalesce(s.position, 0) * s.impressions)::numeric(18,4) as position_sum, s.position as avg_position,
       case when s.impressions > 0 then round(s.clicks::numeric / s.impressions, 4) end as ctr, now() as _loaded_at
  from wh_stg.stg_gtme_search__daily s where s.query is not null and wh_mart.wall(s.company_id);

create or replace view wh_mart.fct_web_daily as
select g.company_id, g.source_relation, g.property_id, g.date_day, g.session_default_channel_group,
       coalesce((select ch.channel_id from wh_mart.dim_channel ch where g.session_default_channel_group = any (ch.ga4_groups)), wh_mart.channel_of(g.session_default_channel_group)) as channel_id,
       g.sessions, g.engaged_sessions, g.new_users, g.total_users, g.key_events, now() as _loaded_at
  from wh_stg.stg_gtme_google_analytics__daily g where g.session_default_channel_group is not null and g.landing_page is null and wh_mart.wall(g.company_id);

create or replace view wh_mart.fct_web_page_daily as
select g.company_id, g.source_relation, g.property_id, g.date_day, g.landing_page, g.sessions, g.key_events, now() as _loaded_at
  from wh_stg.stg_gtme_google_analytics__daily g where g.landing_page is not null and wh_mart.wall(g.company_id);

-- Events: today's kinds mapped to the Segment-style names (reply → email_replied, meeting → meeting_booked, …).
create or replace view wh_mart.fct_event as
with e as (
  select ev.*, case ev.kind when 'reply' then 'email_replied' when 'meeting' then 'meeting_booked' when 'visit' then 'page_viewed' when 'page_view' then 'page_viewed'
                 when 'click' then 'email_link_clicked' when 'ad_click' then 'ad_engaged' else ev.kind end as name
    from wh.events ev
)
select e.company_id, md5(e.source || '|' || e.external_id || '|' || e.at::text) as event_id,
       coalesce(c.event_name, 'other') as event_name, coalesce(c.segment_event, 'Other') as segment_event, coalesce(c.event_type, 'track') as event_type,
       e.at as occurred_at, e.source as source_system, e.external_id as source_event_id, e.account_id, e.person_id, e.deal_id, e.content_id,
       e.props->>'campaign_key' as campaign_key,
       coalesce(e.props->>'channel_id', wh_mart.channel_of(e.props->>'utm_medium'), wh_mart.channel_of(e.source),
                case when e.name = 'page_viewed' then 'direct' end, 'other') as channel_id,
       e.props->>'utm_source' as utm_source, e.props->>'utm_medium' as utm_medium, e.props->>'utm_campaign' as utm_campaign,
       e.props->>'utm_content' as utm_content, e.props->>'utm_term' as utm_term, e.props->>'page_url' as page_url, e.props->>'referrer' as referrer,
       coalesce(c.is_touch, false) as is_touch, e.props as properties, now() as _loaded_at
  from e left join wh_mart.seed_event_catalog c on c.event_name = e.name
 where wh_mart.wall(e.company_id);

-- Deal touches: touches before the deal opened (90 days back), one per account x channel x campaign
-- x day, credit three ways; a deal with none gets one 'unattributed' row so every model's weights add up to 1.
create or replace view wh_mart.fct_deal_touch as
with deals as (
  select d.company_id, d.deal_id, d.account_id, d.created_at, d.closed_at from wh_mart.fct_deal d where not d.is_deleted and d.created_at is not null
), touches as (
  select d.deal_id, d.company_id, d.created_at, e.event_id, e.event_name, e.channel_id, e.campaign_key, e.content_id, e.occurred_at,
         e.occurred_at <= d.created_at as is_pre_creation,
         row_number() over (partition by d.deal_id, e.channel_id, coalesce(e.campaign_key, ''), date_trunc('day', e.occurred_at) order by e.occurred_at) as nth_that_day
    from deals d join wh_mart.fct_event e on e.company_id = d.company_id and e.account_id = d.account_id and e.is_touch
   where e.occurred_at >= d.created_at - interval '90 days' and e.occurred_at <= coalesce(d.closed_at, now())
), kept as (
  select t.*, count(*) filter (where t.is_pre_creation) over (partition by t.deal_id) as n,
         row_number() over (partition by t.deal_id, t.is_pre_creation order by t.occurred_at, t.event_id) as k
    from touches t where t.nth_that_day = 1
)
select k.company_id, k.deal_id, k.event_id, k.occurred_at,
       greatest(0, extract(day from k.created_at - k.occurred_at))::int as days_before_created,
       case when k.is_pre_creation then k.k end::int as touch_number, k.n::int as touch_count,
       k.event_name, k.channel_id, k.campaign_key, k.content_id, k.is_pre_creation,
       (case when k.is_pre_creation and k.k = 1 then 1 else 0 end)::numeric(9,6) as first_touch_weight,
       (case when k.is_pre_creation and k.k = k.n then 1 else 0 end)::numeric(9,6) as last_touch_weight,
       (case when k.is_pre_creation then 1.0 / k.n else 0 end)::numeric(9,6) as linear_weight,
       90 as lookback_days, now() as _loaded_at
  from kept k
union all
select d.company_id, d.deal_id, 'none', null, null, null, 0, null, 'unattributed', null, null, true, 1, 1, 1, 90, now()
  from deals d where not exists (select 1 from kept k where k.deal_id = d.deal_id and k.is_pre_creation);

-- One simple metric per day and slice; the reader (pipeline/wh/metrics.ts) adds days up and does ratios.
create or replace view wh_mart.agg_metric_daily as
with deal_created as (select company_id, created_at::date as date_day, source_system, amount_usd from wh_mart.fct_deal where not is_deleted and is_new_business and created_at is not null),
     deal_closed as (select company_id, closed_at::date as date_day, source_system, amount_usd, stage_category from wh_mart.fct_deal where not is_deleted and closed_at is not null)
select company_id, date_day, 'deals_created' as metric_name, 'total' as slice_type, '' as slice_value, count(*)::numeric as value from deal_created group by 1, 2
union all select company_id, date_day, 'deals_created', 'source_system', source_system, count(*) from deal_created group by 1, 2, 5
union all select company_id, date_day, 'pipeline_created', 'total', '', sum(amount_usd) from deal_created group by 1, 2
union all select company_id, date_day, 'pipeline_created', 'source_system', source_system, sum(amount_usd) from deal_created group by 1, 2, 5
union all select company_id, date_day, 'deals_won', 'total', '', count(*) from deal_closed where stage_category = 'won' group by 1, 2
union all select company_id, date_day, 'deals_lost', 'total', '', count(*) from deal_closed where stage_category = 'lost' group by 1, 2
union all select company_id, date_day, 'won_revenue', 'total', '', sum(amount_usd) from deal_closed where stage_category = 'won' group by 1, 2
union all select company_id, date_day, 'ad_spend', 'total', '', sum(spend_usd) from wh_mart.fct_ad_daily group by 1, 2
union all select company_id, date_day, 'ad_spend', 'platform', platform, sum(spend_usd) from wh_mart.fct_ad_daily group by 1, 2, 5
union all select company_id, date_day, 'ad_spend', 'campaign', campaign_key, sum(spend_usd) from wh_mart.fct_ad_daily group by 1, 2, 5
union all select company_id, date_day, 'ad_clicks', 'total', '', sum(clicks) from wh_mart.fct_ad_daily group by 1, 2
union all select company_id, date_day, 'ad_clicks', 'platform', platform, sum(clicks) from wh_mart.fct_ad_daily group by 1, 2, 5
union all select company_id, date_day, 'organic_clicks', 'total', '', sum(clicks) from wh_mart.fct_search_daily group by 1, 2
union all select company_id, date_day, 'organic_clicks', 'search_engine', search_engine, sum(clicks) from wh_mart.fct_search_daily group by 1, 2, 5
union all select company_id, date_day, 'organic_impressions', 'total', '', sum(impressions) from wh_mart.fct_search_daily group by 1, 2
union all select company_id, date_day, 'organic_impressions', 'search_engine', search_engine, sum(impressions) from wh_mart.fct_search_daily group by 1, 2, 5
union all select company_id, date_day, 'sessions', 'total', '', sum(sessions) from wh_mart.fct_web_daily group by 1, 2
union all select company_id, date_day, 'sessions', 'channel', channel_id, sum(sessions) from wh_mart.fct_web_daily group by 1, 2, 5
union all select company_id, date_day, 'key_events', 'total', '', sum(key_events) from wh_mart.fct_web_daily group by 1, 2
union all select company_id, date_day, 'key_events', 'channel', channel_id, sum(key_events) from wh_mart.fct_web_daily group by 1, 2, 5;

-- ---- market models: shared across customers, so no company_id (except the judgments) --------------------
-- One number per keyword x place x language x month: Google Ads keyword ideas first, then bought keyword data, then competitor
-- estimates; which source won is kept.
create or replace view wh_mart.fct_keyword_month as
select f.keyword_norm, f.location_code, f.language_code, f.month, k.keyword_text, f.source as source_relation,
       f.volume, f.cpc_low_usd, f.cpc_high_usd, f.competition, f.competition_index,
       (select count(distinct a.domain) from wh.fct_advertiser_keyword_month a where a.keyword_norm = f.keyword_norm and a.location_code = f.location_code
          and a.language_code = f.language_code and a.month = f.month and a.kind = 'paid')::int as advertisers_bidding,
       f._call_id, f._loaded_at
  from (select f.*, row_number() over (partition by keyword_norm, location_code, language_code, month
                                       order by case source when 'google_ads_planner' then 1 when 'keyword_data' then 2 else 3 end, _loaded_at desc) as rk
          from wh.fct_keyword_month f) f
  join wh.dim_keyword k on k.keyword_norm = f.keyword_norm and k.location_code = f.location_code and k.language_code = f.language_code
 where f.rk = 1;

create or replace view wh_mart.fct_advertiser_keyword_month as
select a.domain, a.keyword_norm, a.location_code, a.language_code, a.month, a.kind, a.kind = 'paid' as is_paid, a.source as source_relation,
       a.est_cpc_usd, a.est_monthly_cost_usd, a.position, a._call_id, a._loaded_at
  from wh.fct_advertiser_keyword_month a;

-- This company's latest judgment of each keyword (company-walled).
create or replace view wh_mart.fct_keyword_judgment as
select j.company_id, j.keyword_norm, j.location_code, j.language_code, j.run_id, j.icp_prob, j.rung, j.model, j.rubric_version, j.judged_at as _loaded_at
  from (select j.*, row_number() over (partition by company_id, keyword_norm, location_code, language_code order by judged_at desc) as rk from wh.fct_keyword_judgment j) j
 where j.rk = 1 and wh_mart.wall_text(j.company_id);

-- One row per competitor ad, with how long it ran and the latest reading of its angle and offer.
create or replace view wh_mart.dim_market_ad as
select a.ad_key, a.platform, a.platform_ad_id, a.advertiser_domain, a.advertiser_name, a.format, a.headline, a.body, a.cta,
       a.landing_url, a.library_url, a.picture_url, a.asset_sha256, a.platform_started, a.first_seen_at, a.last_seen_at,
       a.running as is_running,
       greatest(0, (a.last_seen_at::date - coalesce(a.platform_started, a.first_seen_at::date)))::int as days_running,
       (select count(*) from wh.fct_market_ad_week w where w.ad_key = a.ad_key)::int as weeks_seen,
       t.tags->>'angle' as angle, t.tags->>'offer' as offer, t.tags->>'audience' as audience, t.tags->>'hook' as hook,
       t.model as tag_model, t.prompt_version as tag_prompt_version,
       a._source as source_relation, a._call_id, a._loaded_at
  from wh.dim_market_ad a
  left join lateral (select * from wh.fct_market_ad_tag t where t.ad_key = a.ad_key order by t.tagged_at desc limit 1) t on true;

create or replace view wh_mart.fct_market_ad_week as
select w.ad_key, a.platform, a.advertiser_domain, w.week_start, w.seen_at as _loaded_at
  from wh.fct_market_ad_week w join wh.dim_market_ad a on a.ad_key = w.ad_key;

-- ---- access -------------------------------------------------------------------------------------------------------------
do $$ begin
  grant usage on schema wh_mart to wh_reader;
  grant select on all tables in schema wh_mart to wh_reader;
  grant execute on all functions in schema wh_mart to wh_reader;
  alter default privileges in schema wh_mart grant select on tables to wh_reader;
exception when others then null; end $$;
-- Staging is for models only: agents never read it.
do $$ begin revoke all on schema wh_stg from wh_reader; exception when others then null; end $$;
