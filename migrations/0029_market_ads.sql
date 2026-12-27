-- 0029_market_ads.sql: competitors' ads in the warehouse, stored once for everyone (ads are public),
-- keyed by the platform's own ad id; each picture once by its fingerprint; a row per week an ad is seen running; what the
-- vision model read from each picture, per model and prompt version. Plus TikTok as a fourth ad platform per competitor.

alter table competitor_watch add column if not exists track_tiktok_ads boolean not null default false;

-- One ad, as the platform's library shows it. ad_key = platform || ':' || platform_ad_id.
create table if not exists wh.dim_market_ad (
  ad_key text primary key,
  platform text not null check (platform in ('linkedin', 'google', 'meta', 'tiktok')),
  platform_ad_id text not null,
  advertiser_domain text not null,
  advertiser_name text,
  format text,
  headline text,
  body text,
  cta text,
  landing_url text,
  library_url text,
  picture_url text,
  asset_sha256 text,
  platform_started date,
  first_seen_at timestamptz not null default now(),
  last_seen_at timestamptz not null default now(),
  running boolean not null default true,
  _source text,
  _call_id text,
  _loaded_at timestamptz not null default now()
);
create index if not exists dim_market_ad_domain on wh.dim_market_ad (advertiser_domain, platform, running);

-- One picture or video file, stored once (R2 key by fingerprint).
create table if not exists wh.dim_creative_asset (
  asset_sha256 text primary key,
  media_type text not null,
  storage_key text not null,
  bytes integer,
  width integer,
  height integer,
  _loaded_at timestamptz not null default now()
);

-- One ad x one week (Monday) it was seen running. Append-only.
create table if not exists wh.fct_market_ad_week (
  ad_key text not null,
  week_start date not null,
  seen_at timestamptz not null default now(),
  primary key (ad_key, week_start)
);

-- What the vision model read from an ad, per run. A new model or prompt adds rows; old ones stay.
create table if not exists wh.fct_market_ad_tag (
  ad_key text not null,
  model text not null,
  prompt_version text not null,
  tags jsonb not null,
  tagged_at timestamptz not null default now(),
  primary key (ad_key, model, prompt_version)
);
