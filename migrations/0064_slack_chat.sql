-- 0056_slack_chat.sql: chat with the agents in Slack ("Slack, One app ... make a decision
-- based on what Rakazo is doing"). One GTM Engineers Slack app; a workspace installs it once for one company. People
-- are linked to company members (by email, or a code from the app); a channel can name the agent that answers there.
-- The bot token is a client secret (client_secrets, sealed), never here. Slack messages are not stored: only ids, the
-- link between people, and the approvals waiting for a click.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create table if not exists slack_installs (
  team_id text primary key,
  company_id uuid not null references workspaces on delete cascade,
  team_name text not null default '',
  bot_user_id text not null default '',
  installed_by text,
  installed_at timestamptz not null default now(),
  removed_at timestamptz
);
create index if not exists slack_installs_company on slack_installs (company_id);

create table if not exists slack_people (
  team_id text not null references slack_installs on delete cascade,
  slack_user text not null,
  company_id uuid not null references workspaces on delete cascade,
  email text not null,
  linked_by text not null default 'email',            -- email | code
  linked_at timestamptz not null default now(),
  primary key (team_id, slack_user)
);

create table if not exists slack_link_codes (
  code text primary key,
  company_id uuid not null references workspaces on delete cascade,
  email text not null,
  expires_at timestamptz not null
);

create table if not exists slack_channels (
  team_id text not null references slack_installs on delete cascade,
  channel_id text not null,
  company_id uuid not null references workspaces on delete cascade,
  name text not null default '',
  agent text not null default 'chief',
  updated_at timestamptz not null default now(),
  primary key (team_id, channel_id)
);

-- Slack resends an event it thinks we missed: each event id is handled once.
create table if not exists slack_events (
  event_id text primary key,
  at timestamptz not null default now()
);

-- An agent's proposed action, waiting for Allow or Deny in Slack.
create table if not exists slack_asks (
  id text primary key,
  company_id uuid not null references workspaces on delete cascade,
  team_id text not null,
  channel text not null,
  ts text not null default '',
  agent text not null,
  did text not null,
  action jsonb not null,
  need text not null default 'editor',
  state text not null default 'asked' check (state in ('asked', 'allowed', 'denied', 'failed')),
  decided_by text,
  decided_at timestamptz,
  created_at timestamptz not null default now()
);
