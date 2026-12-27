-- 0025_social_talking_points.sql: talking points the customer's AI draws from the latest trending posts per
-- topic (Viral posts). One row per topic; a new read replaces it. state: writing | ready | failed.
create table if not exists social_talking_points (
  company_id uuid not null,
  topic text not null,
  state text not null default 'writing',
  points jsonb,
  posts jsonb,
  error text,
  made_at timestamptz not null default now(),
  primary key (company_id, topic)
);
