-- 0064_page_seo_checks.sql: what this changes and why (one line).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.

-- 0064_page_seo_checks.sql: after a page is published, and weekly, its live copy is read (a free fetch) and the parts
-- Google reads are compared with the first look: title, description, canonical, noindex, H1, structured data, status.
create table if not exists page_seo_checks (
  company_id text not null,
  url text not null,
  page_id text,                                    -- the Search page it came from, when it did
  baseline jsonb,                                  -- the first good look
  last jsonb,                                      -- the latest look
  issues jsonb not null default '[]',              -- [{ part, was, now, level, say }]
  checked_at timestamptz,
  primary key (company_id, url)
);
