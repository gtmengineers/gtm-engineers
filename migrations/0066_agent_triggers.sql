-- 0058_agent_triggers.sql: agents start work when something happens ("All right, go
-- ahead"). Step 1 + 2: the trigger engine and CRM changes.
--   agent_triggers   a company's triggers: the event, filters, what to do (run a playbook or ask an agent), a daily
--                    cap (20), the budget that pays, on/off. Off until switched on.
--   trigger_events   every event once (kept 30 days): the CRM's deal created / moved stage / won / lost, written by a
--                    database trigger on wh.deals, so HubSpot and Zoho both feed it with no change to their syncs.
--                    A deal that existed before the first sync isn't "created" (created more than 2 days before).
--   trigger_runs     which trigger ran for which event (each pair once), or why it didn't.
-- A new event queues one triggers.match job per company (database only, no AI); a burst shares one job.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create table if not exists agent_triggers (
  company_id uuid not null references workspaces on delete cascade,
  id text not null,
  name text not null,
  event text not null check (event in ('crm.deal.created', 'crm.deal.stage', 'crm.deal.won', 'crm.deal.lost')),
  filters jsonb not null default '{}',               -- { stages?: string[], minAmount?: number, source?: 'hubspot'|'zoho' }
  then_do jsonb not null,                            -- { kind: 'playbook', id } | { kind: 'ask', agent, say }
  daily_cap int not null default 20 check (daily_cap between 1 and 500),
  budget_id text references spend_budgets (id) on delete set null,
  enabled boolean not null default false,
  created_by text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  primary key (company_id, id)
);

create table if not exists trigger_events (
  id bigserial primary key,
  company_id uuid not null references workspaces on delete cascade,
  kind text not null,
  source text not null,
  ref text not null,                                 -- the deal's id at the source
  data jsonb not null default '{}',                  -- name, stage, from, amount, currency
  at timestamptz not null default now(),
  processed_at timestamptz
);
create index if not exists trigger_events_open on trigger_events (company_id) where processed_at is null;
create index if not exists trigger_events_recent on trigger_events (company_id, at desc);

create table if not exists trigger_runs (
  company_id uuid not null,
  trigger_id text not null,
  event_id bigint not null references trigger_events on delete cascade,
  state text not null check (state in ('started', 'capped', 'failed')),
  job_id uuid,
  note text,
  at timestamptz not null default now(),
  primary key (company_id, trigger_id, event_id),
  foreign key (company_id, trigger_id) references agent_triggers on delete cascade
);
create index if not exists trigger_runs_today on trigger_runs (company_id, trigger_id, at desc);

-- One triggers.match job per company at a time (a queued one takes every new event).
create or replace function pipeline.queue_trigger_match(c uuid) returns void language plpgsql as $$
declare j uuid;
begin
  if exists (select 1 from pipeline.jobs where company_id = c and kind = 'triggers.match' and state = 'queued') then return; end if;
  insert into pipeline.jobs (company_id, kind, why, input) values (c, 'triggers.match', 'event', '{}') returning id into j;
  perform graphile_worker.add_job('b_run', json_build_object('id', j::text), max_attempts => 1, job_key => j::text);
end $$;

create or replace function pipeline.deal_events() returns trigger language plpgsql as $$
declare k text; d jsonb;
begin
  if tg_op = 'INSERT' then
    if new.created_at is null or new.created_at < now() - interval '2 days' then return null; end if;
    k := 'crm.deal.created';
  elsif new.won is distinct from old.won and new.won is not null then
    k := case when new.won then 'crm.deal.won' else 'crm.deal.lost' end;
  elsif new.stage is distinct from old.stage then
    k := 'crm.deal.stage';
  else
    return null;
  end if;
  d := jsonb_build_object('name', new.name, 'stage', new.stage, 'amount', new.amount, 'currency', new.currency,
                          'from', case when tg_op = 'UPDATE' then old.stage end);
  insert into pipeline.trigger_events (company_id, kind, source, ref, data) values (new.company_id, k, new.source, new.external_id, d);
  -- Only companies with a trigger switched on queue a match.
  if exists (select 1 from pipeline.agent_triggers where company_id = new.company_id and enabled) then
    perform pipeline.queue_trigger_match(new.company_id);
  end if;
  return null;
end $$;
drop trigger if exists deal_events_ins on wh.deals;
drop trigger if exists deal_events_upd on wh.deals;
create trigger deal_events_ins after insert on wh.deals for each row execute function pipeline.deal_events();
create trigger deal_events_upd after update on wh.deals for each row execute function pipeline.deal_events();
