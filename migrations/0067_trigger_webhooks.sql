-- 0059_trigger_webhooks.sql: webhooks and form fills start agents (step 3; "go ahead with
-- step 3"). Each webhook trigger has its own address: a long random token, kept as a hash (to find the trigger) and
-- sealed (to show the address again with a copy button). A new address replaces the old one at once.
-- enabled_at: a trigger runs only on what happens after it's switched on (never a replay; Test with the last event
-- shows what it would have done).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table agent_triggers drop constraint if exists agent_triggers_event_check;
alter table agent_triggers add constraint agent_triggers_event_check
  check (event in ('crm.deal.created', 'crm.deal.stage', 'crm.deal.won', 'crm.deal.lost', 'webhook'));
alter table agent_triggers add column if not exists hook_hash text;
alter table agent_triggers add column if not exists hook_sealed text;
create unique index if not exists agent_triggers_hook on agent_triggers (hook_hash) where hook_hash is not null;
alter table agent_triggers add column if not exists enabled_at timestamptz;
update agent_triggers set enabled_at = updated_at where enabled and enabled_at is null;
