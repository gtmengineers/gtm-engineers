-- 0005_agent_access.sql: the customer's own AI (Claude Code, Cursor, ChatGPT) works in their company.
-- Workspace API keys get scopes (read, draft) instead of a role; AI apps sign in with OAuth 2.1 (dynamic client
-- registration + PKCE), which gives short access tokens and rotating refresh tokens; every tool call an outside AI makes
-- is written to action_audit.
alter table api_keys add column if not exists scopes text[] not null default '{read}';
update api_keys set scopes = '{read,draft}' where role = 'edit' and scopes = '{read}';

-- An AI app that registered itself (RFC 7591). Public clients only: no secret, PKCE required.
create table if not exists oauth_clients (
  id text primary key,
  name text not null,
  redirect_uris text[] not null,
  created_at timestamptz not null default now()
);

-- A one-time code from the approve screen; 10 minutes, used once. Only the code's SHA-256 is kept.
create table if not exists oauth_codes (
  code_hash text primary key,
  client_id text not null references oauth_clients(id) on delete cascade,
  workspace_id uuid not null,
  email text not null,
  scopes text[] not null,
  redirect_uri text not null,
  code_challenge text not null,
  expires_at timestamptz not null,
  used_at timestamptz
);

-- A signed-in AI app: one row per approval. Access tokens last an hour; refresh tokens 30 days and change on every use.
create table if not exists oauth_grants (
  id uuid primary key default gen_random_uuid(),
  client_id text not null references oauth_clients(id) on delete cascade,
  workspace_id uuid not null,
  email text not null,
  scopes text[] not null,
  access_hash text unique,
  access_expires_at timestamptz,
  refresh_hash text unique,
  refresh_expires_at timestamptz,
  revoked_at timestamptz,
  last_used_at timestamptz,
  created_at timestamptz not null default now()
);
create index if not exists oauth_grants_ws on oauth_grants (workspace_id) where revoked_at is null;

-- Every tool call from an outside AI: who, through what, which tool, whether it changed anything, how it went.
create table if not exists action_audit (
  id bigserial primary key,
  workspace_id uuid not null,
  actor text not null,              -- the person's email, or the key's name
  via text not null,                -- 'key:<prefix>' or 'app:<client name>'
  tool text not null,
  writes boolean not null,
  ok boolean not null,
  input jsonb,
  error text,
  ms int,
  created_at timestamptz not null default now()
);
create index if not exists action_audit_ws_time on action_audit (workspace_id, created_at desc);
