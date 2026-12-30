-- The daily summary across tools: one row for each number of each tool on each day, so a question that spans many tools
-- is one query. A view over the final tables, so it can't say anything else than they do. Days are UTC.
create view wh_mart.fct_daily_number with (security_barrier = true) as
select x.company_id, x.date_day, x.source, x.number_name, x.currency_code::text as currency_code, x.value, now() as _loaded_at
  from (
    select a.company_id::text as company_id, a.date_day, case a.platform when 'facebook_ads' then 'meta_ads' else a.platform end as source, n.name as number_name,
           case when n.name = 'ad_spend' then a.currency_code end as currency_code, sum(n.v)::numeric as value
      from wh_mart.fct_ad_daily a
      cross join lateral (values ('ad_spend', a.spend::numeric), ('ad_clicks', a.clicks::numeric), ('ad_leads', a.leads::numeric), ('ad_conversions', a.conversions::numeric)) n(name, v)
     group by 1, 2, 3, 4, 5
    union all
    select s.company_id::text as company_id, s.date_day, case s.search_engine when 'bing' then 'bing_webmaster' else 'search_console' end, n.name, null, sum(n.v)
      from wh_mart.fct_search_daily s cross join lateral (values ('search_clicks', s.clicks::numeric), ('search_impressions', s.impressions::numeric)) n(name, v)
     group by 1, 2, 3, 4
    union all
    select w.company_id::text as company_id, w.date_day, 'google_analytics', n.name, null, sum(n.v)
      from wh_mart.fct_web_daily w cross join lateral (values ('website_visits', w.sessions::numeric), ('website_key_events', w.key_events::numeric)) n(name, v)
     group by 1, 2, 4
    union all
    select c.company_id::text as company_id, c.date_day, 'clarity', n.name, null, sum(n.v)
      from wh_mart.fct_session_page_daily c
      cross join lateral (values ('recorded_visits', c.sessions::numeric), ('dead_clicks', c.dead_click_count::numeric), ('rage_clicks', c.rage_click_count::numeric)) n(name, v)
     where c.is_whole_site group by 1, 2, 4
    union all
    select b.company_id::text as company_id, (b.created_at at time zone 'UTC')::date, b.calendar, 'calls_booked', null, count(*)
      from wh_mart.fct_booking b where not b.is_canceled group by 1, 2, 3
    union all
    select d.company_id::text as company_id, (d.created_at at time zone 'UTC')::date, d.source, 'deals_created', null, count(*)
      from wh.deals d where wh_mart.wall(d.company_id) group by 1, 2, 3
    union all
    select d.company_id::text as company_id, (d.closed_at at time zone 'UTC')::date, d.source, 'deals_won', null, count(*)
      from wh.deals d where d.won and d.closed_at is not null and wh_mart.wall(d.company_id) group by 1, 2, 3
    union all
    select d.company_id::text as company_id, (d.closed_at at time zone 'UTC')::date, d.source, 'amount_won', nullif(d.currency, ''), sum(d.amount)
      from wh.deals d where d.won and d.closed_at is not null and wh_mart.wall(d.company_id) group by 1, 2, 3, 5
    union all
    select o.company_id::text as company_id, (o.occurred_at at time zone 'UTC')::date, o.app, case o.activity_type when 'sent' then 'cold_emails_sent' else 'cold_email_replies' end, null, count(*)
      from wh_mart.fct_outbound_activity o where o.activity_type in ('sent', 'reply') group by 1, 2, 3, 4
    union all
    select g.company_id::text as company_id, (g.occurred_at at time zone 'UTC')::date, 'buying_signals', 'buying_signals', null, count(*)
      from wh_mart.fct_buying_signal g group by 1, 2
    union all
    select p.company_id::text as company_id, (p.created_timestamp at time zone 'UTC')::date, p.platform, 'posts_published', null, count(*)
      from wh_mart.fct_post p group by 1, 2, 3
    union all
    select e.company_id::text as company_id, (e.send_timestamp at time zone 'UTC')::date, e.platform, 'newsletters_sent', null, count(*)
      from wh_mart.fct_email_campaign e group by 1, 2, 3
  ) x
 where x.date_day is not null and x.value is not null;

do $$ begin
  grant select on wh_mart.fct_daily_number to wh_reader;
exception when undefined_object then null; end $$;
