-- 0027_social_comment_seen.sql: which LinkedIn posts Comment today already showed, and which ones the person
-- commented on or skipped, so a post never comes back and an author rests for 7 days after a comment.
-- action: shown | commented | skipped. One row per post per company; the latest action wins.
create table if not exists social_comment_seen (
  company_id uuid not null,
  post_id text not null,
  author text not null default '',
  action text not null default 'shown',
  shown_at timestamptz not null default now(),
  at timestamptz not null default now(),
  primary key (company_id, post_id)
);
create index if not exists social_comment_seen_author on social_comment_seen (company_id, author, action, at desc);
