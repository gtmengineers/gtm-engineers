-- What the app keeps outside the warehouse joins its final tables, so one read-only query can answer a question across
-- everything: posts, booked calls, cold email, replies, rankings, AI answers, playbooks with their numbers, and the
-- app's own costs. Views over the rows the app already keeps: nothing is copied, so nothing can be counted twice.
-- security_barrier: the company wall is checked before any condition in the reader's own query.
create or replace function wh_mart.num(v jsonb) returns numeric language sql immutable as $$
  select case when jsonb_typeof(v) = 'number' then (v #>> '{}')::numeric end
$$;

create or replace view wh_mart.fct_post with (security_barrier = true) as
select p.company_id, p.platform, p.post_key, p.url, left(p.body, 600) as text, p.posted_at,
       wh_mart.num(p.numbers->'views') as views, wh_mart.num(p.numbers->'reach') as reach,
       wh_mart.num(p.numbers->'likes') as likes, wh_mart.num(p.numbers->'comments') as comments,
       wh_mart.num(p.numbers->'reposts') as reposts, wh_mart.num(p.numbers->'saves') as saves,
       wh_mart.num(p.numbers->'sent') as sent, wh_mart.num(p.numbers->'opens') as opens,
       wh_mart.num(p.numbers->'clicks') as clicks, wh_mart.num(p.numbers->'open_rate') as open_rate,
       wh_mart.num(p.numbers->'click_rate') as click_rate, wh_mart.num(p.numbers->'unsubs') as unsubscribes,
       wh_mart.num(p.numbers->'subscribers') as new_subscribers, wh_mart.num(p.numbers->'follows') as new_followers,
       p.source as numbers_from, p.read_at
  from pipeline.own_posts p where wh_mart.wall(p.company_id);

create or replace view wh_mart.fct_booking with (security_barrier = true) as
select b.company_id, b.source as calendar, b.external_id as booking_id, b.event as event_name, b.booked_at, b.cancelled
  from pipeline.calendar_bookings b where wh_mart.wall(b.company_id);

create or replace view wh_mart.fct_outbound_event with (security_barrier = true) as
select e.workspace_id as company_id, e.at as occurred_at, e.kind, e.app, e.campaign_id, c.name as campaign_name,
       lower(e.email) as email, e.mailbox, e.step, e.variant
  from pipeline.outbound_events e
  left join pipeline.outbound_campaigns c on c.workspace_id = e.workspace_id and c.app = e.app and c.external_id = e.campaign_id
 where wh_mart.wall(e.workspace_id);

create or replace view wh_mart.fct_outbound_reply with (security_barrier = true) as
select r.workspace_id as company_id, r.received_at, r.app, r.campaign_id, c.name as campaign_name, lower(r.email) as email,
       r.name, r.company, r.title, r.subject, left(r.body, 600) as text, r.intent, r.status, r.answered_at
  from pipeline.outbound_replies r
  left join pipeline.outbound_campaigns c on c.workspace_id = r.workspace_id and c.app = r.app and c.external_id = r.campaign_id
 where wh_mart.wall(r.workspace_id);

create or replace view wh_mart.fct_rank_week with (security_barrier = true) as
select k.company_id, k.week, k.keyword, k.market, k.pos as position, k.url, k.depth as places_read, k.checked_at
  from pipeline.rank_checks k where wh_mart.wall_text(k.company_id);

create or replace view wh_mart.fct_ai_answer with (security_barrier = true) as
select a.company_id, a.week, a.question, a.engine, a.run, a.you_at as your_place, a.you_at is not null as names_you,
       a.cited as cites_you, a.brands, a.checked_at
  from pipeline.ai_checks a where wh_mart.wall_text(a.company_id);

create or replace view wh_mart.dim_playbook with (security_barrier = true) as
select g.company_id, g.id as playbook_id, g.title, g.goal, g.state, g.measure->>'kind' as counts, g.measure->>'name' as counts_name,
       wh_mart.num(g.measure->'target') as target, g.measure->>'source' as counted_in, g.limit_usd as monthly_limit_usd,
       g.approved_at, g.created_at
  from pipeline.goal_plans g where wh_mart.wall(g.company_id);

create or replace view wh_mart.fct_playbook_number with (security_barrier = true) as
select n.company_id, n.plan_id as playbook_id, n.day, n.value
  from pipeline.goal_numbers n where wh_mart.wall(n.company_id);

create or replace view wh_mart.fct_app_cost with (security_barrier = true) as
select s.workspace_id as company_id, s.at as occurred_at, s.kind, s.what, s.usd
  from pipeline.spend s where wh_mart.wall_text(s.workspace_id);

-- What people typed into Google before they clicked an ad (term_* metrics, one row per campaign, search and day).
create or replace view wh_mart.fct_ad_search_daily with (security_barrier = true) as
select m.company_id, m.day as date_day, m.source as platform, m.dims->>'account' as account_id, m.dims->>'campaign' as campaign_id,
       (select c.campaign_name from wh_stg.stg_gtme_ads__campaign c where c.company_id = m.company_id and c.platform = m.source and c.campaign_id = m.dims->>'campaign' order by c._extracted_at desc limit 1) as campaign_name,
       m.dims->>'term' as search,
       coalesce(sum(m.value) filter (where m.metric = 'term_clicks'), 0)::bigint as clicks,
       coalesce(sum(m.value) filter (where m.metric = 'term_spend'), 0)::numeric(18,2) as spend,
       coalesce(sum(m.value) filter (where m.metric = 'term_conversions'), 0)::numeric(18,2) as conversions
  from wh.metrics_daily m
 where m.source = 'google_ads' and m.metric in ('term_clicks', 'term_spend', 'term_conversions') and wh_mart.wall(m.company_id)
 group by m.company_id, m.day, m.source, m.dims;

-- The final tables the AI may read were made without the barrier.
do $$ declare v text; begin
  foreach v in array array['dim_source', 'dim_account', 'dim_person', 'dim_campaign', 'fct_ad_daily', 'fct_search_daily',
                           'fct_search_page_daily', 'fct_search_query_daily', 'fct_web_daily', 'fct_web_page_daily', 'fct_event', 'competitors'] loop
    execute format('alter view wh_mart.%I set (security_barrier = true)', v);
  end loop;
end $$;

do $$ begin
  grant select on wh_mart.fct_ad_search_daily, wh_mart.fct_post, wh_mart.fct_booking, wh_mart.fct_outbound_event, wh_mart.fct_outbound_reply, wh_mart.fct_rank_week,
    wh_mart.fct_ai_answer, wh_mart.dim_playbook, wh_mart.fct_playbook_number, wh_mart.fct_app_cost to wh_reader;
  grant execute on function wh_mart.num(jsonb) to wh_reader;
exception when undefined_object then null; end $$;
