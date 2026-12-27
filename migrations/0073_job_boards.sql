-- 0065_job_boards.sql: what this changes and why (one line).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.

-- 0065_job_boards.sql: which public job board a company uses (Greenhouse, Lever, Ashby, Workable), found from its own
-- careers page; read for free each week for hiring signals before any paid jobs search. Shared by domain.
create table if not exists job_boards (
  domain text primary key,
  board text,                                      -- greenhouse | lever | ashby | workable; null = none found
  slug text,
  checked_at timestamptz not null default now()
);
