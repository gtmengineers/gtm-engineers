-- 0110_external_actions.sql: every action that reaches outside the app happens at most once.
-- One ledger for every send, post, publish, schedule, create, update or delete in a customer's other tools (mail,
-- Instantly, LinkedIn, newsletters, Slack, CRMs, site publishing, ads, direct mail, added tools, API columns).
--
-- A row is claimed BEFORE anything leaves the app, keyed by (company, kind, target, revision): the approved revision
-- of what goes out, or a caller's idempotency key. A second window, a retry or a restart finds the row and gets its
-- saved result instead of doing it again. States:
--   claimed    it is going out now (a row left here past its lease, or at a desktop start, becomes uncertain)
--   done       it went out; result_id / result hold the provider's answer
--   failed     the provider definitely refused it (nothing happened): a new explicit yes may claim it again
--   uncertain  it may have gone out (a lost response, a timeout, a crash): nothing retries it; the provider is asked
--              where that's possible, else the person is asked "check this first" (a Work card)
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.
create table if not exists external_actions (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  kind text not null,
  target text not null,
  revision text not null default '',
  state text not null default 'claimed' check (state in ('claimed', 'done', 'failed', 'uncertain')),
  idem_key text not null,
  tries int not null default 1,
  what text not null default '',
  input jsonb,
  approved_by uuid references users on delete set null,
  approval text,
  result_id text,
  result jsonb,
  error text,
  claimed_at timestamptz not null default now(),
  done_at timestamptz,
  resolved_by uuid references users on delete set null,
  unique (company_id, kind, target, revision)
);
create index if not exists external_actions_claimed on external_actions (claimed_at) where state = 'claimed';
create index if not exists external_actions_uncertain on external_actions (company_id) where state = 'uncertain';
create index if not exists external_actions_target on external_actions (company_id, kind, target);

-- Standing rules a person switches on (and can see and switch off): e.g. 'crm.write', background CRM writes without
-- a yes each time. No row = off.
create table if not exists external_action_rules (
  company_id uuid not null references workspaces on delete cascade,
  rule text not null,
  on_since timestamptz,
  set_by uuid references users on delete set null,
  set_at timestamptz not null default now(),
  primary key (company_id, rule)
);
