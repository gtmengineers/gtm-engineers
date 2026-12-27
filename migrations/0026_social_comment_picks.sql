-- 0026_social_comment_picks.sql: the posts worth a comment today, picked and drafted by the customer's AI
-- from the trending LinkedIn posts. One row per company; a new pick replaces it. state: writing | ready | failed.
create table if not exists social_comment_picks (
  company_id uuid primary key,
  state text not null default 'writing',
  picks jsonb,
  posts jsonb,
  error text,
  made_at timestamptz not null default now()
);
