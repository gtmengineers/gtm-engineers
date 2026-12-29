-- 0170_own_posts_and_lessons.sql: what the company publishes and how it did, so the agents learn from it.
-- "once it gets the data … is it able to read the data and then able to suggest, proactively or
-- not?" and "The multi-step plans should become a playbook … on the sidebar so that the users can move them up and down".
--   post_accounts   the accounts the person switched on: where they post, how it is read, when it is read next
--   own_posts       one row per post they published, with its newest numbers
--   own_post_reads  the numbers day by day (a post keeps moving for a few days)
--   post_reviews    each review of the results: what it looked at and what it said
--   lessons         what worked, in one sentence with the posts behind it: suggested, on (every later draft is told), off
--   playbook_order  the order the person gave their playbooks in the sidebar (an approved plan with several steps is one)
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

create table if not exists post_accounts (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  platform text not null check (platform in ('linkedin', 'x', 'threads', 'instagram', 'substack', 'newsletter')),
  handle text not null,                              -- as the platform names it (a profile address, a username)
  via text not null default 'public' check (via in ('public', 'connected', 'given')),
  enabled boolean not null default true,
  next_at timestamptz default now(),                 -- when it is read next (null: never by itself)
  last_at timestamptz,
  last_error text,
  created_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  unique (company_id, platform, handle)
);
create index if not exists post_accounts_due on post_accounts (next_at) where enabled;

create table if not exists own_posts (
  company_id uuid not null references workspaces on delete cascade,
  platform text not null,
  post_key text not null,                            -- its address without the tracking part, else a hash of its words
  account_id uuid references post_accounts on delete cascade,
  url text,
  body text not null default '',
  posted_at timestamptz,
  numbers jsonb not null default '{}',               -- { likes, comments, reposts, views, sent, opens, clicks, … }
  source text not null,                              -- public | connected | given (typed, pasted or uploaded)
  created_at timestamptz not null default now(),
  read_at timestamptz not null default now(),
  primary key (company_id, platform, post_key)
);
create index if not exists own_posts_newest on own_posts (company_id, posted_at desc);

create table if not exists own_post_reads (
  company_id uuid not null references workspaces on delete cascade,
  platform text not null,
  post_key text not null,
  day date not null,
  numbers jsonb not null,
  primary key (company_id, platform, post_key, day)
);

create table if not exists post_reviews (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  posts int not null default 0,                      -- posts old enough to compare
  said text not null,
  found int not null default 0,                      -- lessons it suggested
  created_at timestamptz not null default now()
);
create index if not exists post_reviews_newest on post_reviews (company_id, created_at desc);

create table if not exists lessons (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  platform text not null,
  rule text not null,                                -- what to do in the next drafts, one sentence
  why text not null default '',
  posts jsonb not null default '[]',                 -- the posts behind it (their keys)
  with_usual double precision not null default 0,    -- the middle result of those posts, and of the others then
  without_usual double precision not null default 0,
  metric text not null default 'responses',
  state text not null default 'suggested' check (state in ('suggested', 'on', 'off', 'no')),
  decided_at timestamptz,
  decided_by uuid references users on delete set null,
  outcome jsonb,                                     -- { at, after, before, posts } once enough posts followed it
  created_at timestamptz not null default now()
);
create index if not exists lessons_company on lessons (company_id, state, created_at desc);

create table if not exists playbook_order (
  company_id uuid primary key references workspaces on delete cascade,
  ids text[] not null default '{}',                  -- 'plan:<id>' and 'pb:<id>', the most important first
  updated_by uuid references users on delete set null,
  updated_at timestamptz not null default now()
);

create or replace function pipeline.posts_changed() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from new_rows loop
    perform pipeline.notify_views(r.company_id, array['chief.posts']);
  end loop;
  return null;
end $$;
do $$
declare t text;
begin
  foreach t in array array['post_accounts', 'own_posts', 'post_reviews', 'lessons'] loop
    execute format('drop trigger if exists %I_seen_ins on %I', t, t);
    execute format('drop trigger if exists %I_seen_upd on %I', t, t);
    execute format('create trigger %I_seen_ins after insert on %I referencing new table as new_rows for each statement execute function pipeline.posts_changed()', t, t);
    execute format('create trigger %I_seen_upd after update on %I referencing new table as new_rows for each statement execute function pipeline.posts_changed()', t, t);
  end loop;
end $$;

-- The sidebar's list follows every change to a plan, a playbook or their order.
create or replace function pipeline.playbook_list_changed() returns trigger language plpgsql as $$
begin
  perform pipeline.notify_views(coalesce(new.company_id, old.company_id), array['chief.playbookList']);
  return null;
end $$;
do $$
declare t text;
begin
  foreach t in array array['goal_plans', 'playbooks', 'playbook_order'] loop
    execute format('drop trigger if exists %I_list_seen on %I', t, t);
    execute format('create trigger %I_list_seen after insert or update or delete on %I for each row execute function pipeline.playbook_list_changed()', t, t);
  end loop;
end $$;
