-- 0047_b_health.sql: the new stack's health watch: a heartbeat per process (the worker's minute tick, the web
-- server) so "worker down" is seen from outside it, and the slow view answers (over 1.5 s), kept for 7 days.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.
create table if not exists ops_heartbeats (
  name text primary key,                 -- worker | web
  at timestamptz not null default now(),
  detail jsonb not null default '{}'
);
create table if not exists ops_slow_views (
  id bigserial primary key,
  view text not null,                    -- the view, list or item id (never its parameters)
  ms int not null,
  company_id uuid,
  at timestamptz not null default now()
);
create index if not exists ops_slow_views_at on ops_slow_views (at desc);
