-- 0031_landing_snapshots.sql: screenshots of the pages competitors' ads send people to, for "before and after".
-- Shared market data like wh.dim_market_ad (public pages, one row per look), the picture stored once per fingerprint
-- in R2 under market-landing/<sha>.<ext>. Append-only: a look that finds the same picture still adds a row (so "last
-- checked" is true), and "changed" is a new fingerprint against the one before.
create table if not exists wh.fct_landing_snapshot (
  url            text        not null,           -- the page without tracking codes
  domain         text        not null,           -- the advertiser's domain
  taken_at       timestamptz not null default now(),
  image_sha256   text        not null,
  storage_key    text        not null,
  _call_id       text,
  _source        text        not null default 'screenshot',
  _loaded_at     timestamptz not null default now(),
  primary key (url, taken_at)
);
create index if not exists fct_landing_snapshot_domain on wh.fct_landing_snapshot (domain, taken_at desc);
