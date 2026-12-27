-- 0014_guest_posts.sql: Guest posts in PR. Sites in the company's niche that take guest posts
-- (their "write for us" page), scored by authority; the editor as a contact; topic ideas and the pitch written by the
-- customer's own AI; the draft (with a link back) once the editor says yes; and the live link, checked weekly.
create table if not exists pr_guest_posts (
  id text primary key,
  company_id text not null,
  domain text not null,
  name text not null default '',
  guidelines_url text not null default '',
  guidelines text not null default '',              -- the first part of their guidelines page, as found
  recent jsonb not null default '[]'::jsonb,        -- recent post titles on the site: [{ title, url }]
  authority int,                                    -- 0-100 domain authority
  linking_domains int,
  topic text not null default '',
  editor_id text,                                   -- pr_journalists row (kind editor)
  ideas jsonb not null default '[]'::jsonb,         -- [{ title, why }] written by the customer's AI
  ideas_state text,                                 -- writing | waiting_ai | failed
  chosen int,                                       -- which idea the editor picked
  draft text,
  draft_state text,                                 -- writing | waiting_ai | failed
  checks jsonb not null default '{}'::jsonb,        -- { words, links_to_us, em_dashes, max_words }
  state text not null default 'idea',               -- idea | pitched | accepted | drafted | published | skipped
  pitch_id text,
  live_url text,
  link_state text,                                  -- live | missing | unreachable
  link_checked_at timestamptz,
  found_at timestamptz not null default now(),
  unique (company_id, domain)
);
create index if not exists pr_guest_posts_live on pr_guest_posts (link_checked_at) where live_url is not null;
