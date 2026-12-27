-- 0024_social_trending.sql: the trending feed behind Viral posts. Posts on LinkedIn and X for the company's
-- topics, kept for 30 days. network: linkedin | x. One row per post per company; re-reads update the numbers.
create table if not exists social_trending (
  company_id uuid not null,
  network text not null,
  id text not null,
  topic text not null,
  author text not null default '',
  handle text,
  role text,
  followers integer,
  text text not null default '',
  url text,
  picture text,
  posted_at timestamptz,
  likes integer not null default 0,
  comments integer not null default 0,
  shares integer not null default 0,
  saves integer,
  kind text not null default 'text',
  read_at timestamptz not null default now(),
  primary key (company_id, network, id)
);
create index if not exists social_trending_recent on social_trending (company_id, posted_at desc);
