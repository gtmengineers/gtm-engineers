-- 0060_trigger_replies.sql: a reply starts an agent.
-- Replies the reply inbox sorts (Instantly) become 'reply' events; Smartlead and HeyReach post theirs to the trigger's
-- own address. Each event keeps the reply's kind (interested, wants a meeting, not now …) for the filter.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table agent_triggers drop constraint if exists agent_triggers_event_check;
alter table agent_triggers add constraint agent_triggers_event_check
  check (event in ('crm.deal.created', 'crm.deal.stage', 'crm.deal.won', 'crm.deal.lost', 'webhook', 'reply'));
