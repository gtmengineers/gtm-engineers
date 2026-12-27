-- 0003_competitor_structure.sql: a monthly site-structure snapshot per company × site (competitors and the
-- company's own site), for Competitors › Site structure and Compare.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.

create table if not exists competitor_structure (
  company_id text not null,
  domain text not null,
  period text not null,                            -- 'YYYY-MM'
  mine boolean not null default false,             -- the company's own site
  counts jsonb not null default '{}'::jsonb,       -- sitemap counts: folders (2 levels), a few sample addresses, lastmod range; never every address
  outlines jsonb not null default '{}'::jsonb,     -- section → one sample page's outline (headings, words, links, schema, call to action)
  takeaways jsonb,                                 -- [{ text, section, skip }] written by the company's own AI; null until written
  take_status text not null default 'none',        -- none | writing | done | waiting_ai | failed
  cost_usd numeric not null default 0,
  why text not null default '',
  at timestamptz not null default now(),
  primary key (company_id, domain, period)
);
create index if not exists competitor_structure_company on competitor_structure (company_id, period desc);
