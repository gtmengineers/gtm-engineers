-- 0021_competitor_tracking.sql: what to track for each competitor, each with its own switch, so a company
-- picks what to track (website, LinkedIn, Google ads, Meta ads …), can pause it, and sees the cost first. The row already holds the website-changes switch (alerts).
alter table competitor_watch add column if not exists track_search boolean not null default true;     -- Google search data (monthly research)
alter table competitor_watch add column if not exists track_linkedin boolean not null default true;   -- LinkedIn company page
alter table competitor_watch add column if not exists track_li_ads boolean not null default false;    -- LinkedIn ads
alter table competitor_watch add column if not exists track_g_ads boolean not null default false;     -- Google ads
alter table competitor_watch add column if not exists track_meta_ads boolean not null default false;  -- Meta (Facebook, Instagram) ads
-- The first look for ads: how many each platform showed, and the advertiser name it matched ({ linkedin: { n, name }, … }).
alter table competitor_watch add column if not exists ads_found jsonb;
alter table competitor_watch add column if not exists ads_looked_at timestamptz;

-- Every ad seen on a competitor, per platform; a check marks new ones and ones no longer running.
create table if not exists competitor_ads (
  company_id text not null,
  domain text not null,
  platform text not null,                          -- linkedin | google | meta
  ad_id text not null,
  advertiser text,
  headline text,
  body text,
  picture text,
  url text,
  format text,
  started text,
  first_seen timestamptz not null default now(),
  last_seen timestamptz not null default now(),
  running boolean not null default true,
  primary key (company_id, domain, platform, ad_id)
);
create index if not exists competitor_ads_company on competitor_ads (company_id, domain, platform, last_seen desc);
