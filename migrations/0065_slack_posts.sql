-- 0057_slack_posts.sql: agents post to Slack (step 2). The admin picks one channel for the morning brief,
-- the weekly review and Work items for no one in particular; Work items for a person go to them in a DM. Each Work item
-- posted is remembered (channel + message ts) so a click in Slack or in the app updates the same message.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table slack_installs add column if not exists post_channel text;
alter table slack_installs add column if not exists post_channel_name text;

create table if not exists slack_need_posts (
  company_id uuid not null references workspaces on delete cascade,
  need_id text not null,
  team_id text not null,
  channel text not null,
  ts text not null,
  posted_at timestamptz not null default now(),
  primary key (company_id, need_id)
);
