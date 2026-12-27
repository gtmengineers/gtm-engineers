-- 0011_presenters.sql: AI presenter video ads. The presenters a company can use: made-up people (made
-- as photos with GPT Image) or the customer's own (a founder), which needs their written consent. Videos themselves are
-- creatives (kind 'video'); their job folders live with the other ad jobs.
create table if not exists presenters (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  name text not null,
  persona text,                        -- who they look like (made-up people)
  still_key text not null,             -- the photo (ads/<company>/presenters/<id>.jpg)
  source text not null,                -- made | customer
  consent text,                        -- customer: who gave permission, in their words
  voice_id text,                       -- a preferred voice
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists presenters_company on presenters (company_id, created_at desc);
