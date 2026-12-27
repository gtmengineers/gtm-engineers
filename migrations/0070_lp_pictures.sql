-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.

-- 0062_lp_pictures.sql: "Your pictures", the company's own pictures for landing pages (uploaded, or copied from an approved creative).
create table if not exists lp_pictures (
  id uuid primary key default gen_random_uuid(),
  company_id text not null,
  key text not null unique,                        -- lp-share/<co>/up-….png (public, served by /api/lp/share)
  name text not null default '',
  source text not null default 'upload',           -- upload | creative
  creative_id uuid,
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists lp_pictures_company on lp_pictures (company_id, created_at desc);
