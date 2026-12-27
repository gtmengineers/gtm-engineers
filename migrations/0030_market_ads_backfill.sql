-- 0030_market_ads_backfill.sql: ads already collected per company (competitor_ads) copied once into
-- the shared warehouse, so Competitor research shows them before the next weekly check. One row per platform + ad id
-- (the earliest first-seen and latest last-seen across companies); a week row for each week between them.
insert into wh.dim_market_ad (ad_key, platform, platform_ad_id, advertiser_domain, advertiser_name, format, headline, body, library_url, picture_url, first_seen_at, last_seen_at, running, _source)
select distinct on (platform, ad_id) platform || ':' || ad_id, platform, ad_id, domain, advertiser, format, headline, body, url, picture,
       min(first_seen) over (partition by platform, ad_id), max(last_seen) over (partition by platform, ad_id), bool_or(running) over (partition by platform, ad_id), 'backfill'
  from competitor_ads
 where platform in ('linkedin', 'google', 'meta', 'tiktok')
 order by platform, ad_id, last_seen desc
on conflict (ad_key) do nothing;

insert into wh.fct_market_ad_week (ad_key, week_start)
select a.ad_key, w::date
  from wh.dim_market_ad a,
       generate_series(date_trunc('week', a.first_seen_at), date_trunc('week', a.last_seen_at), interval '7 days') as w
 where a._source = 'backfill'
on conflict do nothing;
