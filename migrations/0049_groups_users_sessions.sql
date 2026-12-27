-- 0041_groups_users_sessions.sql: sign-in and the workspace → group → company model for the new app.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
--   tenants          the "workspace": one install, one server, one set of provider accounts and one bill
--   company_groups   a group of companies inside it (an agency's or a holding's 3–4 companies)
--   workspaces       stays the company (company_id everywhere); it gains group_id
--   users            a person, by email (and their Google id once they sign in with Google)
--   memberships      a person's role on a whole group or on one company: owner | editor | viewer. A company role wins
--                    over the group's for that company.
--   login_links      email sign-in links (only the hash of the token; 15 minutes; one use, spent by a click, not a GET)
--   oauth_states     Google sign-in's state + PKCE verifier between the redirect and the callback (10 minutes)
--   sessions         a signed-in browser (only the hash of the cookie) and the company it's working in
-- The old app's members/staff tables and its Supabase sign-in are untouched; the new app reads these.

create table if not exists tenants (
  id uuid primary key default gen_random_uuid(),
  name text not null,
  created_at timestamptz not null default now()
);

create table if not exists company_groups (
  id uuid primary key default gen_random_uuid(),
  tenant_id uuid not null references tenants on delete cascade,
  name text not null,
  created_at timestamptz not null default now()
);
create index if not exists company_groups_tenant on company_groups (tenant_id);

alter table workspaces add column if not exists group_id uuid references company_groups on delete set null;
create index if not exists workspaces_group on workspaces (group_id);

create table if not exists users (
  id uuid primary key default gen_random_uuid(),
  email text not null unique check (email = lower(email)),
  name text not null default '',
  google_sub text unique,
  created_at timestamptz not null default now(),
  last_seen timestamptz
);

create table if not exists memberships (
  user_id uuid not null references users on delete cascade,
  scope text not null check (scope in ('group', 'company')),
  scope_id uuid not null,                            -- company_groups.id or workspaces.id
  role text not null check (role in ('owner', 'editor', 'viewer')),
  added_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  primary key (user_id, scope, scope_id)
);
create index if not exists memberships_scope on memberships (scope, scope_id);

create table if not exists login_links (
  token_hash text primary key,
  email text not null,
  next text not null default '/agent',
  expires_at timestamptz not null,
  used_at timestamptz,
  created_at timestamptz not null default now()
);
create index if not exists login_links_email on login_links (email, created_at desc);

create table if not exists oauth_states (
  state_hash text primary key,
  verifier text not null,
  next text not null default '/agent',
  expires_at timestamptz not null
);

create table if not exists sessions (
  id_hash text primary key,
  user_id uuid not null references users on delete cascade,
  company_id uuid references workspaces on delete set null,
  created_at timestamptz not null default now(),
  expires_at timestamptz not null,
  last_seen timestamptz not null default now()
);
create index if not exists sessions_user on sessions (user_id);
