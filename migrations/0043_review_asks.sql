-- 0035_review_asks.sql: each "Ask a teammate" email for a Search page's outline or draft, so the page can say
-- "sent 2 min ago", Remind is held to once an hour on the server, and a failed email keeps its reason.
create table if not exists review_asks (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  page_id text not null,
  what text not null check (what in ('outline', 'draft')),
  email text not null,
  asked_by text not null default '',
  invited boolean not null default false,
  email_error text,
  sent_at timestamptz not null default now()
);
create index if not exists review_asks_page on review_asks (workspace_id, page_id, what, email, sent_at desc);
