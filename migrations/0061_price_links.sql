-- 0053_price_links.sql: one private link per influencer asked for a price (the price form): they type their
-- price on a small public page instead of a reply someone copies in by hand.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create table if not exists price_links (
  token text primary key,                 -- random, in the link; the only thing the page knows
  company_id uuid not null,
  playbook_id text not null,
  person_key text not null,               -- the booster's key in goal.PEOPLE.<playbook>
  created_at timestamptz not null default now(),
  answered_at timestamptz,
  answers int not null default 0,         -- a person may correct their price a few times, not endlessly
  unique (company_id, playbook_id, person_key)
);
