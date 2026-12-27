-- 0004_lp_snapshot_order.sql: served landing-page snapshots are written in the order their compiles started.
-- Every change to a live page starts a compile in the background; two quick changes (an edit, then Approve) could
-- finish out of order and leave the older compile served. Each compile now takes a number from this sequence before it
-- reads anything, and a write or an unpublish only lands when its number is higher than the page's last one.
create sequence if not exists abm_lp_snapshot_seq;
create table if not exists abm_lp_snapshot_order (
  page_id text primary key,
  seq bigint not null,                               -- the newest compile (or unpublish) that landed for this page
  updated_at timestamptz not null default now()
);
