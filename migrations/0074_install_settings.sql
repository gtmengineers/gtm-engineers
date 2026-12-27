-- 0066_install_settings.sql: what this changes and why (one line).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. For create index concurrently (no transaction allowed), make the first line: -- migrate: no-transaction
-- Tables live in the pipeline schema (search_path is set to pipeline, public, extensions); the warehouse is wh.

-- 0066_install_settings.sql: settings for the whole install, not one company: the email server (SMTP)
-- and file storage a self-hoster sets up once. Values are sealed (AES-256-GCM) like client_secrets.
create table if not exists install_settings (
  key text primary key,
  value text not null,
  updated_by text,
  updated_at timestamptz not null default now()
);
