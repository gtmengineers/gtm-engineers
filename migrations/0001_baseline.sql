-- Pipeline agent schema. Lives in its own Postgres schema so it never collides with the app's tables.
-- Every row carries workspace_id (one workspace per client). The client's own tool connections: see engine/connections.ts.
create extension if not exists pgcrypto schema public;   -- pinned: on Supabase it already lives in `extensions`, so this is a no-op there
create schema if not exists pipeline;
set search_path to pipeline, public, extensions;  -- Supabase keeps pgcrypto in `extensions`

create table if not exists workspaces (
  id uuid primary key default gen_random_uuid(),
  name text not null,
  max_concurrency int not null default 10,
  paused boolean not null default false,
  created_at timestamptz not null default now()
);

-- Entity graph: one record per company / person per workspace, facts merged across tables.
create table if not exists entities (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  kind text not null,                                -- company | person
  key text not null,                                 -- normalized domain or linkedin slug
  attrs jsonb not null default '{}',
  updated_at timestamptz not null default now(),
  unique (workspace_id, kind, key)
);

create table if not exists tables (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null,
  entity_type text not null default 'company',
  brief jsonb not null default '{}',                 -- ICP captured by the agent
  created_at timestamptz not null default now()
);

create table if not exists columns (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  key text not null,
  name text not null,
  kind text not null,                                -- input | formula | enrichment | waterfall | ai | judge
  config jsonb not null default '{}',
  run_condition text,
  depends_on text[] not null default '{}',
  position int not null,
  version int not null default 1,
  unique (table_id, key)
);

create table if not exists rows (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  position bigserial,
  entity_id uuid references entities,
  source text,
  data jsonb not null default '{}',                  -- full source record, readable as {{_source.field}}
  created_at timestamptz not null default now()
);
create index if not exists rows_table_idx on rows (table_id, position);

create table if not exists cells (
  row_id uuid not null references rows on delete cascade,
  column_id uuid not null references columns on delete cascade,
  table_id uuid not null,
  status text not null default 'empty',              -- empty | queued | running | done | no_result | skipped | error | on_hold
  value jsonb,
  raw jsonb,
  column_version int,
  cost_usd numeric not null default 0,
  payer text,                                        -- client | managed | included
  error text,
  updated_at timestamptz not null default now(),
  primary key (row_id, column_id)
);
create index if not exists cells_table_idx on cells (table_id, status);

create table if not exists runs (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  column_keys text[] not null,
  triggered_by text not null,                        -- ui | agent | mcp | api
  status text not null default 'running',            -- running | done | paused | failed
  total int not null default 0,
  done int not null default 0,
  est_cost_usd numeric not null default 0,
  created_at timestamptz not null default now(),
  finished_at timestamptz
);

create table if not exists provider_calls (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null,
  run_id uuid,
  row_id uuid,
  column_key text,
  operation text not null,
  provider text,
  payer text not null,                               -- client | managed
  cache_key text not null,
  request jsonb,
  response jsonb,
  outcome text not null,                             -- hit | miss | error | cached
  cost_usd numeric not null default 0,
  reserved_usd numeric not null default 0,
  treg_call_id text,                                 -- backend call id, for reconciling with its ledger
  latency_ms int,
  created_at timestamptz not null default now()
);
create index if not exists provider_calls_ws_idx on provider_calls (workspace_id, created_at desc);

-- Cache is per workspace: data bought with a client's key belongs to that client.
create table if not exists provider_cache (
  workspace_id uuid not null,
  cache_key text not null,
  operation text not null,
  outcome text not null,
  response jsonb,
  expires_at timestamptz not null,
  primary key (workspace_id, cache_key)
);

create table if not exists agent_threads (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  table_id uuid references tables on delete set null,
  status text not null default 'idle',               -- idle | waiting_user | waiting_approval
  pending jsonb,                                     -- open ask_user / propose_plan tool call
  created_at timestamptz not null default now()
);

create table if not exists agent_messages (
  id bigserial primary key,
  thread_id uuid not null references agent_threads on delete cascade,
  role text not null,                                -- user | assistant
  content jsonb not null,                            -- Anthropic message content blocks
  created_at timestamptz not null default now()
);

-- Rows sent to the client's sequencer, after the person reviewed them.
create table if not exists sends (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  row_id uuid not null references rows on delete cascade,
  app text not null,                                 -- smartlead | instantly
  campaign_id text not null,
  campaign_name text,
  email text not null,
  first_line text,
  created_at timestamptz not null default now(),
  unique (row_id, app, campaign_id)
);

-- Plays: a trigger, steps (the columns of a run's table) and where results go.
-- Draft edits change `spec`; Publish copies it to `live_spec` as a new version (★ review 1: nothing runs live unpublished).
create table if not exists plays (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null,
  template text,
  status text not null default 'draft',              -- draft | live | paused
  trigger jsonb not null default '{"type":"manual"}', -- {type: manual|schedule|webhook|csv|segment, every?, segment_id?}
  spec jsonb not null default '{}',                  -- {source, columns, writeback, destinations}
  live_spec jsonb,
  live_trigger jsonb,
  version int not null default 0,
  webhook_token text unique not null default encode(gen_random_bytes(12), 'hex'),
  next_run_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table if not exists play_versions (
  play_id uuid not null references plays on delete cascade,
  version int not null,
  name text not null,
  spec jsonb not null,
  trigger jsonb not null,
  created_at timestamptz not null default now(),
  primary key (play_id, version)
);

create table if not exists play_runs (
  id uuid primary key default gen_random_uuid(),
  play_id uuid not null references plays on delete cascade,
  version int not null,                              -- 0 = a test of the draft
  test boolean not null default false,
  trigger text not null,                             -- manual | schedule | webhook | csv | segment | test
  table_id uuid references tables on delete set null,
  status text not null default 'running',            -- running | done | failed
  records_in int not null default 0,
  summary jsonb,                                     -- {written, by_branch, sent, destinations}
  error text,
  created_at timestamptz not null default now(),
  finished_at timestamptz
);
create index if not exists play_runs_play_idx on play_runs (play_id, created_at desc);
alter table tables add column if not exists play_run_id uuid;

-- Audiences: the entities above are the People and Companies records; plays write back to them.
alter table entities add column if not exists name text;
alter table entities add column if not exists created_at timestamptz not null default now();
create table if not exists segments (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  kind text not null,                                -- company | person
  name text not null,
  filters jsonb not null default '[]',               -- [{field, op: is|is_not|contains|gte|lte|exists|missing, value}]
  created_at timestamptz not null default now()
);
-- Who was in a segment when a play last ran over it (for "new member in segment").
create table if not exists segment_seen (
  segment_id uuid not null references segments on delete cascade,
  play_id uuid not null references plays on delete cascade,
  entity_id uuid not null references entities on delete cascade,
  primary key (segment_id, play_id, entity_id)
);
alter table plays add column if not exists inputs jsonb not null default '{}';  -- the answers the spec was built from
alter table agent_threads add column if not exists play_id uuid references plays on delete cascade;

-- Outbound setup per client: who they sell to (every play reads it), which of their tools are connected, and how far
-- setup got.
create table if not exists outbound_settings (
  workspace_id uuid primary key references workspaces on delete cascade,
  icp jsonb not null default '{}',                   -- {offer, industries[], employees_min, employees_max, countries[], titles[], never[]}
  connections jsonb not null default '{}',           -- {claude: true, instantly: true, hubspot: true, slack: true, ...}
  setup jsonb not null default '{}',                 -- {step, done, plays: [ids]}
  updated_at timestamptz not null default now()
);
-- People the customer said no to in Review: never offered again.
create table if not exists skips (
  row_id uuid primary key references rows on delete cascade,
  email text,
  reason text,
  created_at timestamptz not null default now()
);

-- A client's own API keys for "API call" steps, referenced as {{secret.NAME}}; never returned by any tool.
-- Plain text in dev; a vault reference in production.
create table if not exists client_secrets (
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null,
  value text not null,
  primary key (workspace_id, name)
);
-- Saved steps, reusable in any play for any client.
create table if not exists functions (
  id uuid primary key default gen_random_uuid(),
  name text not null,
  description text,
  step jsonb not null,
  created_at timestamptz not null default now()
);

-- The website read at signup. Cached per domain and market for 7 days, so a second signup for the same site
-- is free; the cost is kept for the ledger check.
create table if not exists site_reads (
  domain text not null,
  market text not null default 'auto',
  result jsonb not null,
  read_at timestamptz not null default now(),
  cost_usd numeric(10,4) not null default 0,
  primary key (domain, market)
);
-- Each workspace's pages and a hash of their text, so the weekly re-read only re-reads what changed.
create table if not exists site_pages (
  workspace_id text not null,
  url text not null,
  hash text not null,
  read_at timestamptz not null default now(),
  primary key (workspace_id, url)
);
-- Fixed-window counters for the read's limits (3 per workspace an hour, 20 per IP a day). Same table works on Supabase.
create table if not exists rate_limits (
  key text not null,
  window_start timestamptz not null,
  count integer not null default 0,
  primary key (key, window_start)
);
-- What a weekly re-read found: Home shows "Your website changed · N pages" until it's seen, and the Brain takes the facts.
create table if not exists site_changes (
  id text primary key,
  workspace_id text not null,
  domain text not null,
  pages jsonb not null,
  facts jsonb not null,
  seen boolean not null default false,
  at timestamptz not null default now()
);
create index if not exists site_changes_ws on site_changes (workspace_id, seen);

-- The cost log. A company is a workspace. Every paid action opens a ledger row before it runs and settles it
-- after with what the providers really charged (Outbound's data calls are logged in too).
alter table workspaces add column if not exists domain text;
alter table workspaces add column if not exists owner_email text;

-- The usual cost of each action (est_usd per unit), shown before a run.
create table if not exists price_list (
  action_key text primary key,
  agent text not null,
  label text not null,
  credits numeric not null,
  unit text not null default 'action',
  active boolean not null default true,
  est_usd numeric not null default 0,                 -- the expected cost per unit
  updated_by text not null default 'seed',
  updated_at timestamptz not null default now()
);

create table if not exists ledger (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  user_id text not null default '',
  agent text not null,
  action_key text not null,
  credits numeric not null,
  usd_cost numeric not null default 0,
  units numeric not null default 1,
  ref text not null default '',
  status text not null default 'reserved',            -- reserved | settled | refunded
  at timestamptz not null default now()
);
create index if not exists ledger_company_at on ledger (company_id, at desc);
create index if not exists ledger_reserved on ledger (company_id) where status = 'reserved';

-- ---- Auth and access ---------------------------------------------------------------------------
-- A company is a workspace. Only approved, unpaused companies can sign in.
alter table workspaces add column if not exists domain text not null default '';
alter table workspaces add column if not exists domain_join boolean not null default false;   -- anyone @domain may join as Viewer
alter table workspaces add column if not exists status text not null default 'approved';      -- requested | approved | paused | rejected
alter table workspaces add column if not exists approved_at timestamptz;
alter table workspaces add column if not exists approved_by text;

-- People in a company. user_id is filled the first time they sign in (Supabase Auth's user id).
create table if not exists members (
  workspace_id uuid not null references workspaces on delete cascade,
  email text not null,                                -- lower-case
  user_id uuid,
  name text not null default '',
  role text not null default 'member',                -- owner | admin | member
  card text,                                          -- marketing | sdr | designer | freelancer | viewer | admin
  access jsonb not null default '{}',                 -- { agent: none|view|edit|approve } for members
  invited_at timestamptz,
  joined_at timestamptz,
  last_active timestamptz,
  primary key (workspace_id, email)
);
create index if not exists members_email on members (email);
create index if not exists members_user on members (user_id);

-- Invites: to one email, or a single-use link (email null). Only the hash of the token is stored.
create table if not exists invites (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  email text,
  role text not null default 'member',
  card text,
  access jsonb not null default '{}',
  token_hash text not null unique,
  expires_at timestamptz not null,
  used_at timestamptz,
  used_by text,
  revoked boolean not null default false,
  created_by text not null default '',
  created_at timestamptz not null default now()
);
create index if not exists invites_workspace on invites (workspace_id);

-- Customer tool connections. One row per workspace and tool. Nango (or our own app) holds the sign-in; we keep its status so
-- every "Connect X" and "Reconnect" reads one place. Status: active | initiated | expired | failed | revoked | inactive.
create table if not exists connections (
  company_id uuid not null references workspaces on delete cascade,
  tool_key text not null,                              -- our key (lib/connections.ts): search-console, hubspot, …
  provider text not null default 'nango',              -- nango | native
  account_id text,                                     -- Nango connection id (never a token)
  status text not null default 'initiated',
  connected_by text not null default '',
  connected_at timestamptz,
  last_checked_at timestamptz,
  last_error text,
  primary key (company_id, tool_key)
);

-- Each company's workspace state as one document per store ('search', 'gtm', 'swipe'),
-- so teammates share it instead of each browser keeping its own. Optimistic versioning: a save names the version it
-- started from and loses (409) if someone else saved first. A bridge until each agent's data moves to proper tables.
create table if not exists company_state (
  company_id text not null,
  key text not null,
  doc jsonb not null,
  version integer not null default 1,
  updated_at timestamptz not null default now(),
  updated_by text not null default '',
  primary key (company_id, key)
);

-- Search & AI: one row per job the browser asks for (the plan, a page's research, outline, draft or
-- revision, a page check, the content audit). The worker runs it and keeps the result here, so it survives the browser
-- closing; the browser polls and puts the result into the workspace. One open job per (company, kind, ref).
create table if not exists search_jobs (
  id text primary key,
  company_id text not null,
  user_id text not null,
  kind text not null,
  ref text not null default '',
  input jsonb not null default '{}'::jsonb,
  status text not null default 'queued',          -- queued | running | done | failed | waiting_ai
  result jsonb,
  error text,
  cost_usd numeric not null default 0,
  hold_id text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists search_jobs_company on search_jobs (company_id, created_at desc);
create unique index if not exists search_jobs_open on search_jobs (company_id, kind, ref) where status in ('queued', 'running');

-- Each company's site pages from its sitemaps (pipeline/search/sitemap.ts), read again after 24 hours.
create table if not exists search_sitemaps (
  company_id text primary key,
  site text not null,
  result jsonb not null,
  fetched_at timestamptz not null default now()
);

-- Search & AI: the weekly rank tracker and AI visibility checks (pipeline/search/weekly.ts), run on the
-- worker each Monday. week = that Monday's date (UTC). One row per keyword per market per week; one row per question ×
-- assistant × run (each question is asked 3 times per assistant). Rows already there are skipped, so a rerun is free.
create table if not exists rank_checks (
  company_id text not null,
  week date not null,
  keyword text not null,
  market text not null default '',
  pos integer,                                     -- null = not in the top 100 (or the depth read)
  url text,
  features jsonb not null default '[]'::jsonb,     -- [{ name, you }]
  depth integer not null default 20,
  cost_usd numeric not null default 0,
  checked_at timestamptz not null default now(),
  primary key (company_id, week, keyword, market)
);
create index if not exists rank_checks_company on rank_checks (company_id, week desc);

create table if not exists ai_checks (
  company_id text not null,
  week date not null,
  prompt_id text not null,
  question text not null,
  engine text not null,                            -- ChatGPT | Gemini | AI Overview
  run integer not null,                            -- 1..3
  text text not null default '',
  brands jsonb not null default '[]'::jsonb,       -- tracked brand names, in the order the answer names them
  named jsonb not null default '[]'::jsonb,        -- every product the answer names (ChatGPT's tags)
  you_at integer,                                  -- your place among the brands named (null = not named)
  cited boolean not null default false,            -- your site is among the sources
  sources jsonb not null default '[]'::jsonb,      -- [{ domain, url }]
  rank_pos integer,                                -- AI Overview only: your organic position on the same page
  cost_usd numeric not null default 0,
  checked_at timestamptz not null default now(),
  primary key (company_id, week, prompt_id, engine, run)
);
create index if not exists ai_checks_company on ai_checks (company_id, week desc);

-- PR & Media: the press desk. One mail pod and one press-desk inbox per company; the company signs up to
-- the request digests (HARO, Source of Sources, Help a B2B Writer) with that address, so their own mailbox stays out of it.
create table if not exists pr_inboxes (
  company_id text primary key,
  pod_id text not null,
  inbox_id text not null unique,
  address text not null,
  suspended text,                                   -- set when the mail service pauses sending (reason code)
  created_at timestamptz not null default now()
);

-- Everything that arrives at a press desk, as received. Only mail from a known digest sender is ever parsed or acted on.
create table if not exists pr_messages (
  id text primary key,
  company_id text not null,
  provider_id text not null unique,
  "from" text not null default '',
  subject text not null default '',
  received_at timestamptz not null default now(),
  text text not null default '',
  html text,
  digest_source text,                               -- HARO | Source of Sources | Help a B2B Writer | null (ignored)
  parsed boolean not null default false,
  requests_found integer not null default 0,
  scan_error text,
  created_at timestamptz not null default now()
);
create index if not exists pr_messages_company on pr_messages (company_id, received_at desc);

-- One journalist request, split out of a digest: what they want, who qualifies, the deadline, our fit and the answer.
create table if not exists pr_requests (
  id text primary key,
  company_id text not null,
  message_id text not null,
  source text not null,
  outlet text not null default '',
  journalist_name text not null default '',
  reply_to text not null default '',
  topic text not null default '',
  wants text not null default '',
  criteria jsonb not null default '[]'::jsonb,
  format text not null default 'quote',             -- quote | data | interview
  deadline timestamptz,
  fit_score integer,
  fit_reasons jsonb not null default '{}'::jsonb,
  hidden boolean not null default false,            -- below the company's bar: kept, not shown by default
  status text not null default 'open',              -- open | drafted | sending | sent | skipped | expired
  draft_state text,                                 -- writing | waiting_ai | failed (while or after drafting)
  draft_error text,
  answer text,
  answer_flags jsonb not null default '[]'::jsonb,
  provider_send_id text,
  sent_at timestamptz,
  created_at timestamptz not null default now(),
  unique (message_id, reply_to, topic)
);
create index if not exists pr_requests_company on pr_requests (company_id, status, deadline);

-- PR settings the server needs: the spokesperson (name, title, bio, their real email for replies), topics, the daily cap
-- on answers, the fit bar and which sources to read.
create table if not exists pr_settings (
  company_id text primary key,
  doc jsonb not null default '{}'::jsonb,
  updated_at timestamptz not null default now()
);

-- ---------------------------------------------------------------------------------------------------------------------
-- ABM: target accounts (one list with Outbound's records), buying committee, signals with decay,
-- plays (drafts / tasks / alerts), the customer's own visitor-ID provider, and the account owners' own mailboxes.
create table if not exists abm_settings (
  company_id text primary key,
  doc jsonb not null default '{}'::jsonb,
  updated_at timestamptz not null default now()
);

create table if not exists abm_accounts (
  id text primary key,
  company_id text not null,
  entity_id text,                                   -- Outbound's company record (entities.id)
  domain text not null,
  name text not null default '',
  tier integer not null default 3 check (tier between 1 and 3),
  owner_email text,
  added_at timestamptz not null default now(),
  added_by text,
  excluded text,                                    -- why it's out of plays: customer | competitor | removed (null = in)
  manual_stage text,                                -- 'opportunity' when someone marks it (no CRM)
  score integer not null default 0,
  score_7d integer not null default 0,              -- the score 7 days ago, for the trend
  stage text not null default 'unknown',            -- unknown | aware | engaged | opportunity
  stage_since timestamptz not null default now(),
  scored_at timestamptz,
  last_signal_at timestamptz,
  enriched_at timestamptz,
  unique (company_id, domain)
);
create index if not exists abm_accounts_company on abm_accounts (company_id, tier, score desc);

create table if not exists abm_stage_history (
  company_id text not null,
  account_id text not null,
  stage text not null,
  at timestamptz not null default now()
);
create index if not exists abm_stage_history_acc on abm_stage_history (company_id, at desc);

create table if not exists abm_people (
  id text primary key,
  company_id text not null,
  account_id text not null,
  entity_id text,                                   -- Outbound's person record, when it came from there
  name text not null default '',
  title text not null default '',
  email text,
  linkedin text,
  role text,                                        -- Economic buyer | Champion | User | Technical | Legal / procurement
  role_source text,                                 -- judged | set | search
  past_champion boolean not null default false,
  replied_at timestamptz,                           -- stop on reply: nothing more goes to this person
  source text not null default 'outbound',          -- outbound | search
  added_at timestamptz not null default now(),
  unique (company_id, account_id, name)
);
create index if not exists abm_people_acc on abm_people (company_id, account_id);

create table if not exists abm_signals (
  id text primary key,
  company_id text not null,
  account_id text,                                  -- null: not in their list (kept in abm_unmatched too)
  domain text,
  person_id text,
  kind text not null,                               -- visit_high | visit | multi_person | form | ad | email_reply | hiring | funding | news | job_change
  weight integer not null default 0,
  at timestamptz not null,
  source text not null,                             -- tag | provider:<name> | enrich | mailbox | manual
  detail jsonb not null default '{}'::jsonb,
  dedupe_key text not null,
  evaluated boolean not null default false,         -- plays looked at it
  created_at timestamptz not null default now(),
  unique (company_id, dedupe_key)
);
create index if not exists abm_signals_acc on abm_signals (company_id, account_id, at desc);
create index if not exists abm_signals_new on abm_signals (company_id) where not evaluated;

-- Companies the visitor tag or provider saw that aren't in the list: "not in your list".
create table if not exists abm_unmatched (
  company_id text not null,
  domain text not null,
  name text not null default '',
  first_seen timestamptz not null default now(),
  last_seen timestamptz not null default now(),
  visits integer not null default 0,
  high_intent integer not null default 0,
  pages jsonb not null default '[]'::jsonb,
  source text not null default '',
  primary key (company_id, domain)
);

-- The customer's own visitor-ID product: API key sealed (AES-256-GCM), or a webhook token for push providers.
create table if not exists abm_providers (
  company_id text not null,
  provider text not null,                           -- a visitor-ID provider key (pipeline/abm/providers)
  sealed text,                                      -- sealed JSON: { apiKey, hookToken }
  config jsonb not null default '{}'::jsonb,        -- non-secret: workspace / account id
  hook_hash text unique,                            -- sha256 of the webhook token (push providers)
  status text not null default 'active',            -- active | failed | off
  last_sync_at timestamptz,
  last_error text,
  synced integer not null default 0,
  created_at timestamptz not null default now(),
  primary key (company_id, provider)
);

-- What plays made: an email draft (Review), a task (LinkedIn connect) or an alert to the account owner.
create table if not exists abm_actions (
  id text primary key,
  company_id text not null,
  account_id text,
  person_id text,
  play text not null,                               -- pricing | champion | multi | ads | manual
  kind text not null,                               -- email | task | alert
  status text not null,                             -- email: writing | waiting_ai | failed | review | sending | sent | skipped | stopped; task/alert: open | done | skipped | stopped
  subject text not null default '',
  body text not null default '',
  flags jsonb not null default '[]'::jsonb,
  signal_id text,
  owner_email text,
  to_email text,
  error text,
  via text,                                         -- outlook | slack | board
  provider_msg_id text,
  thread_id text,
  created_at timestamptz not null default now(),
  sent_at timestamptz,
  replied_at timestamptz,
  done_at timestamptz
);
create index if not exists abm_actions_company on abm_actions (company_id, status, created_at desc);
create index if not exists abm_actions_person on abm_actions (company_id, person_id);

-- Every play decision, including skips with their reason (the Run log).
create table if not exists abm_runs (
  id text primary key,
  company_id text not null,
  play text not null,
  account_id text,
  person_id text,
  signal_id text,
  outcome text not null,                            -- drafted | task | alert | skipped | stopped
  reason text not null default '',
  at timestamptz not null default now()
);
create index if not exists abm_runs_company on abm_runs (company_id, at desc);

-- Each account owner's own Outlook (through Nango, one connection per person).
create table if not exists abm_mailboxes (
  company_id text not null,
  user_email text not null,
  provider text not null,                           -- outlook
  account_id text,
  status text not null default 'initiated',         -- initiated | active | failed | revoked
  connected_at timestamptz,
  primary key (company_id, user_email)
);

-- ---------------------------------------------------------------------------------------------------------------------
-- ABM website tag and personalised pages. No raw IPs anywhere: ip_hash is HMAC(secret, day|company|ip).
create table if not exists abm_tags (
  company_id text primary key,
  public_key text not null unique,                  -- gtme_…; public, not a secret (it's in their page)
  allowed_domains jsonb not null default '[]'::jsonb, -- host names; subdomains allowed; beacons from anywhere else refused
  consent_mode text not null default 'eu_uk',       -- eu_uk (consent required in the EEA and UK) | everywhere
  personalize boolean not null default true,
  installed_at timestamptz,                         -- first beacon
  last_seen_at timestamptz,
  last_seen_url text,
  check_url text,
  check_result jsonb,                               -- loader | gtm_with_key | gtm | not_found | couldnt_read
  checked_at timestamptz,
  created_at timestamptz not null default now()
);

-- One row per counted page view (kept 90 days).
create table if not exists abm_tag_events (
  id bigserial primary key,
  company_id text not null,
  at timestamptz not null default now(),
  path text not null default '',
  account_id text,                                  -- from an ?a= account link token
  version_id text,                                  -- the personalised version shown, if any
  ip_hash text not null,
  session text,                                     -- the loader's random sessionStorage id
  region text not null default '',                  -- eu | other | '' (unknown)
  utm jsonb not null default '{}'::jsonb,
  referrer text not null default ''                 -- host only
);
create index if not exists abm_tag_events_company on abm_tag_events (company_id, at desc);
-- Website visitors: the company behind an unknown visitor's network, when look-up is on.
alter table abm_tag_events add column if not exists visitor_domain text;
alter table abm_tag_events add column if not exists visitor_name text;
alter table abm_tags add column if not exists identify_visitors boolean not null default false;
create table if not exists abm_visitor_companies (
  company_id text not null, ip_hash text not null, domain text, name text, looked_at timestamptz not null default now(),
  primary key (company_id, ip_hash)
);

-- Account link tokens for ?a= in emails and ads: opaque id + HMAC signature; revocable.
create table if not exists abm_account_tokens (
  id text primary key,
  company_id text not null,
  account_id text not null,
  created_at timestamptz not null default now(),
  revoked_at timestamptz
);
create index if not exists abm_account_tokens_acc on abm_account_tokens (company_id, account_id);

-- Personalised versions of the customer's page, shown through the tag.
create table if not exists abm_page_versions (
  id text primary key,
  company_id text not null,
  scope text not null,                              -- tier | industry | account
  scope_value text not null,                        -- '1'..'3' | industry name | abm_accounts.id
  path text not null default '*',                   -- '*' = every page with the slots
  label text not null default '',
  swaps jsonb not null default '{}'::jsonb,         -- { h1, sub, logos[{name}], case{title, quote, link}, cta{text, href} }
  proof_id text,                                    -- the Brain proof item the case study comes from
  competitor_ok boolean not null default false,     -- a person said yes to naming a competitor
  status text not null default 'draft',             -- draft | approved (waiting for the tag) | live | paused
  draft_state text,                                 -- writing | waiting_ai | failed
  draft_error text,
  approved_by text,
  approved_at timestamptz,
  views integer not null default 0,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists abm_page_versions_company on abm_page_versions (company_id, status);

-- ---------------------------------------------------------------------------------------------------------------------
-- ABM LinkedIn Ads: our own LinkedIn Marketing API client. One LinkedIn connection and one ad account per
-- company; tokens sealed (AES-256-GCM, ABM_SECRET_KEY). Spend is on the customer's own ad account, never through us.
create table if not exists abm_linkedin (
  company_id text primary key,
  sealed text,                                      -- sealed JSON: { access, refresh, expires, refreshExpires }
  person_urn text,                                  -- the member who connected (urn:li:person:…)
  scopes text not null default '',
  status text not null default 'active',            -- active | reconnect | off
  expires_at timestamptz,
  ad_account_id text,                               -- numeric id of the picked ad account
  ad_account_name text,
  ad_account_role text,
  currency text,
  org_urn text,                                     -- the ad account's reference (their Company Page), author of image posts
  connected_by text,
  connected_at timestamptz,
  last_error text,
  updated_at timestamptz not null default now()
);

-- One campaign group per tier per ad account (LinkedIn's "campaign group").
create table if not exists abm_li_groups (
  company_id text not null,
  ad_account_id text not null,
  tier integer not null,
  urn text not null,
  created_at timestamptz not null default now(),
  primary key (company_id, ad_account_id, tier)
);

create table if not exists abm_li_campaigns (
  id text primary key,
  company_id text not null,
  tier integer not null default 1,
  name text not null default '',
  status text not null default 'draft',             -- draft | on_hold | ready | pushed | active | paused | failed
  account_ids jsonb not null default '[]'::jsonb,   -- abm_accounts ids (≤ 200, each with a LinkedIn organization)
  titles jsonb not null default '[]'::jsonb,        -- [{ urn, name }]
  seniorities jsonb not null default '[]'::jsonb,   -- [urn]
  locations jsonb not null default '[]'::jsonb,     -- [{ urn, name }]
  objective text not null default 'WEBSITE_VISIT',
  daily_budget numeric not null default 10,
  total_budget numeric not null default 300,
  start_at timestamptz,
  end_at timestamptz,
  landing_url text not null default '',
  creative jsonb not null default '{}'::jsonb,      -- { kind: 'image', imageUrn, fileName, headline, text } | { kind: 'tla', postUrn, author, text }
  not_political boolean not null default true,      -- LinkedIn's political-ads confirmation (checked by default)
  audience_total integer,
  audience_targeting text,                          -- hash of the targeting the count was for
  audience_checked_at timestamptz,
  li_group_urn text,
  li_campaign_urn text,
  li_post_urn text,
  li_creative_urn text,
  tla_state text,                                   -- null | needs_approval | ok
  error text,
  approved_by text,
  approved_at timestamptz,
  launched_at timestamptz,
  spend numeric not null default 0,
  impressions integer not null default 0,
  clicks integer not null default 0,
  last_sync_at timestamptz,
  created_by text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists abm_li_campaigns_company on abm_li_campaigns (company_id, created_at desc);

-- Per-company results (adAnalytics pivot MEMBER_COMPANY, all time): LinkedIn drops companies with fewer than 3 events.
create table if not exists abm_li_results (
  company_id text not null,
  campaign_id text not null,
  org_urn text not null,
  account_id text,                                  -- null: a company not in the list (LinkedIn can report those too)
  impressions integer not null default 0,
  clicks integer not null default 0,
  landing_clicks integer not null default 0,
  engagements integer not null default 0,
  cost numeric not null default 0,
  synced_at timestamptz not null default now(),
  primary key (campaign_id, org_urn)
);
create index if not exists abm_li_results_company on abm_li_results (company_id, account_id);

alter table abm_accounts add column if not exists li_org_urn text;          -- urn:li:organization:{id}
alter table abm_accounts add column if not exists li_org_name text;
alter table abm_accounts add column if not exists li_status text;           -- found | unconfirmed | not_found | picked
alter table abm_accounts add column if not exists li_checked_at timestamptz;

-- ---------------------------------------------------------------------------------------------------------------------
-- PR & Media outreach: angles from the news, journalists found by their bylines, lists, pitch campaigns sent
-- from the press desk (Reply-To the spokesperson), podcasts, listings, coverage. Every contact keeps where and when we
-- found it; a GDPR delete removes the journalist and keeps only a hash of their address so they're never added again.
create table if not exists pr_angles (
  id text primary key,
  company_id text not null,
  day date not null,
  query text not null default '',                  -- the topic, offering or competitor that matched
  match text not null default 'topic',             -- topic | offering | competitor
  news_title text not null,
  news_url text not null,
  news_outlet text not null default '',
  news_by text not null default '',
  published_at timestamptz,
  lines jsonb not null default '{}'::jsonb,        -- { react, data, launch, expert } one-liners from the customer's AI
  draft_state text,                                -- writing | waiting_ai | failed
  dismissed boolean not null default false,
  created_at timestamptz not null default now(),
  unique (company_id, news_url)
);
create index if not exists pr_angles_company on pr_angles (company_id, day desc);

create table if not exists pr_journalists (
  id text primary key,
  company_id text not null,
  name text not null,
  outlet text not null default '',
  outlet_domain text not null default '',
  beat text not null default '',
  kind text not null default 'journalist',         -- journalist | host | author
  email text,
  email_status text not null default 'none',       -- none | verified | catch_all | missing
  email_source text,                               -- how the address was found (shown on the profile)
  email_checked_at timestamptz,
  source text not null default '',                 -- where we found them (a byline URL, a show, a list)
  found_at timestamptz not null default now(),
  notes text not null default '',
  dont_pitch boolean not null default false,
  created_at timestamptz not null default now()
);
create unique index if not exists pr_journalists_who on pr_journalists (company_id, lower(name), outlet_domain);

create table if not exists pr_articles (
  journalist_id text not null references pr_journalists on delete cascade,
  company_id text not null,
  url text not null,
  title text not null,
  published_at timestamptz,
  source text not null default '',
  found_at timestamptz not null default now(),
  primary key (journalist_id, url)
);

create table if not exists pr_lists (
  id text primary key,
  company_id text not null,
  name text not null,
  notes text not null default '',
  created_at timestamptz not null default now()
);
create table if not exists pr_list_members (
  list_id text not null references pr_lists on delete cascade,
  journalist_id text not null references pr_journalists on delete cascade,
  added_at timestamptz not null default now(),
  primary key (list_id, journalist_id)
);

-- Don't pitch: an email, a domain, or (after a GDPR delete) the sha256 of an address.
create table if not exists pr_dont_pitch (
  company_id text not null,
  value text not null,
  kind text not null default 'email',              -- email | domain | hash
  reason text not null default '',
  added_at timestamptz not null default now(),
  primary key (company_id, value)
);

create table if not exists pr_pitches (
  id text primary key,
  company_id text not null,
  kind text not null default 'journalists',        -- journalists | podcast | author
  angle_id text,
  list_id text,
  ref_id text,                                     -- the podcast or best-of list this pitch is for
  title text not null default '',
  angle_kind text not null default 'react',        -- react | data | launch | expert
  subject text not null default '',
  body text not null default '',
  exclusive text not null default 'none',          -- none | exclusive | embargo
  embargo date,
  competitor_ok boolean not null default false,
  state text not null default 'writing',           -- writing | waiting_ai | failed | review | sent
  draft_error text,
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists pr_pitches_company on pr_pitches (company_id, created_at desc);

create table if not exists pr_pitch_msgs (
  id text primary key,
  pitch_id text not null references pr_pitches on delete cascade,
  company_id text not null,
  journalist_id text references pr_journalists on delete set null,
  to_email text,
  to_name text not null default '',
  opening text not null default '',
  state text not null default 'draft',             -- draft | approved | queued | sending | sent | replied
  skipped text,                                    -- left out, with why (cool-down, Don't pitch, removed)
  sent_at timestamptz,
  provider_id text,
  thread_id text,
  follow_text text,
  follow_state text,                               -- draft | sending | sent
  follow_at timestamptz,
  replied_at timestamptz,
  reply_source text,                               -- marked | bcc | desk
  created_at timestamptz not null default now(),
  unique (pitch_id, journalist_id)
);
create index if not exists pr_pitch_msgs_company on pr_pitch_msgs (company_id, state, sent_at);

create table if not exists pr_podcasts (
  id text primary key,
  company_id text not null,
  show_id text not null,
  name text not null,
  publisher text not null default '',
  about text not null default '',
  url text not null default '',
  episodes jsonb not null default '[]'::jsonb,     -- the latest three: [{ title, date, url }]
  last_episode_at timestamptz,
  topic text not null default '',
  host_id text,                                    -- pr_journalists row for the host (kind host)
  guest_sheet text,
  sheet_state text,                                -- writing | waiting_ai | failed
  state text not null default 'idea',              -- idea | pitched | booked | skipped
  pitch_id text,
  found_at timestamptz not null default now(),
  unique (company_id, show_id)
);

-- Listings: review profiles, the review-request draft, the Product Hunt checklist and award states, as one document.
create table if not exists pr_listings (
  company_id text primary key,
  doc jsonb not null default '{}'::jsonb,
  updated_at timestamptz not null default now()
);

create table if not exists pr_best_lists (
  id text primary key,
  company_id text not null,
  url text not null,
  title text not null default '',
  site text not null default '',
  keyword text not null default '',
  position integer,
  ai_cited integer not null default 0,             -- how many AI answers in the latest weekly check cite this page
  author text not null default '',
  author_id text,                                  -- pr_journalists row (kind author)
  mentions_you boolean,
  named jsonb not null default '[]'::jsonb,        -- tracked competitors the page names
  state text not null default 'idea',              -- idea | pitched | listed | skipped
  found_at timestamptz not null default now(),
  checked_at timestamptz,
  unique (company_id, url)
);

create table if not exists pr_coverage (
  id text primary key,
  company_id text not null,
  url text not null,
  title text not null default '',
  outlet text not null default '',
  outlet_domain text not null default '',
  author text not null default '',
  published_at timestamptz,
  snippet text not null default '',
  links_to_you boolean,
  pitch_id text,
  msg_id text,
  request_id text,
  source text not null default 'news',             -- news | company_news
  found_at timestamptz not null default now(),
  shared_at timestamptz,
  unique (company_id, url)
);
create index if not exists pr_coverage_company on pr_coverage (company_id, published_at desc);

-- ---------------------------------------------------------------------------------------------------------------------
-- Account plays: ABM-kind plays built in the shared Plays builder and run by pipeline/abm/runner.ts.
-- A definition (its draft spec), its published versions, and one enrolment per account and person in a play.
create table if not exists abm_play_defs (
  id text primary key,
  company_id text not null,
  name text not null,
  template text,
  legacy text,                                      -- pricing | champion | multi | ads: one of the four original ABM plays
  legacy_live boolean not null default false,       -- true while v1 of a migrated play still runs on the original play code
  status text not null default 'draft',             -- draft | live | paused
  draft jsonb not null,                             -- the spec being edited (pipeline/abm/play-model.ts PlaySpec)
  version integer not null default 0,               -- the live version (0 = never published)
  changed boolean not null default true,            -- the draft differs from the live version
  marks jsonb not null default '{}'::jsonb,         -- per account, what the last scan saw (score crossings, tier/stage entry, quiet)
  scanned_at timestamptz,
  created_by text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists abm_play_defs_company on abm_play_defs (company_id, status);
create unique index if not exists abm_play_defs_legacy on abm_play_defs (company_id, legacy) where legacy is not null;

create table if not exists abm_play_versions (
  play_id text not null,
  company_id text not null,
  version integer not null,
  name text not null default '',
  spec jsonb not null,
  moved boolean not null default false,             -- people already in the play moved to this version on publish
  created_by text,
  created_at timestamptz not null default now(),
  primary key (play_id, version)
);

create table if not exists abm_enrolments (
  id text primary key,
  company_id text not null,
  play_id text not null,
  version integer not null,
  batch text not null,                              -- enrolments started together for one account (account-level steps run once)
  account_id text not null,
  person_id text,                                   -- abm_people.id, or job:<linkedin> for a past champion
  person jsonb not null default '{}'::jsonb,        -- name, title, email, role when enrolled
  signal_id text,
  source text not null default 'trigger',           -- trigger | manual | program
  cursor jsonb not null default '{"i":0}'::jsonb,
  status text not null default 'active',            -- active | waiting | done | stopped | paused | removed
  wake_at timestamptz,
  wait_from timestamptz,
  reason text not null default '',
  started_by text,
  started_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists abm_enrolments_due on abm_enrolments (company_id, status, wake_at);
create index if not exists abm_enrolments_play on abm_enrolments (play_id, account_id, started_at desc);
create index if not exists abm_enrolments_acc on abm_enrolments (company_id, account_id);

alter table abm_runs add column if not exists step text;           -- the step id (account plays)
alter table abm_runs add column if not exists enrolment_id text;

-- ABM 1:1 programs: a dated plan per account from a template, approved by a person (review 1); each touch
-- becomes a draft in Review (review 2, abm_actions play 'program') or a dated task when it's due. Committee people can be
-- marked do-not-contact or "left the company".
create table if not exists abm_programs (
  id text primary key,
  company_id text not null,
  account_id text not null,
  template text not null,                           -- tier1 | expansion | stalled | event
  state text not null default 'draft',              -- draft | approved | paused | ended
  goal text not null default '',
  pain text not null default '',
  exit jsonb not null default '[]'::jsonb,
  weeks int not null default 8,
  owner_email text,
  start_at timestamptz not null default now(),
  created_by text,
  created_at timestamptz not null default now(),
  approved_by text,
  approved_at timestamptz,
  ended_at timestamptz,
  outcome text,                                     -- deal | tier2 | stop
  check_done boolean not null default false
);
create index if not exists abm_programs_company on abm_programs (company_id, account_id);
create table if not exists abm_program_touches (
  id text primary key,
  company_id text not null,
  program_id text not null,
  week int not null default 0,
  day int not null default 0,
  channel text not null,                            -- email | linkedin | ads | page | gift | exec-email | video | case-study | invite | call
  role text,
  person_id text,                                   -- abm_people.id
  owner_email text,
  title text not null default '',
  brief text not null default '',
  due_at timestamptz not null,
  status text not null default 'planned',           -- planned | drafted | task | sent | done | skipped | blocked
  action_id text,                                   -- abm_actions.id once it ran
  note text,
  edited boolean not null default false,
  created_at timestamptz not null default now()
);
create index if not exists abm_program_touches_prog on abm_program_touches (program_id, due_at);
create index if not exists abm_program_touches_due on abm_program_touches (company_id, status, due_at);
alter table abm_people add column if not exists left_at timestamptz;
alter table abm_people add column if not exists dnc boolean not null default false;
-- ABM tables: what a table column found, per column key.
alter table abm_people add column if not exists fields jsonb not null default '{}';
alter table abm_accounts add column if not exists fields jsonb not null default '{}';

-- ABM ads and pages per account. A campaign is per tier, 1:1 (one account, 300+ members) or a 1:few
-- cluster (8–30 similar accounts: tier + industry). Reach per account from LinkedIn's Audience Counts, kept a week.
alter table abm_li_campaigns add column if not exists kind text not null default 'tier';      -- tier | one | cluster
alter table abm_li_campaigns add column if not exists cluster_key text;                       -- 'tier|industry' for clusters, the account id for 1:1
alter table abm_accounts add column if not exists li_reach integer;                           -- LinkedIn members for the committee targeting (0 = under 300)
alter table abm_accounts add column if not exists li_reach_at timestamptz;
alter table abm_accounts add column if not exists li_reach_source text;                       -- linkedin | estimate
-- Matched Audiences (rw_dmp_segments): the buying committee by name, once LinkedIn approves it.
create table if not exists abm_li_segments (
  id text primary key,
  company_id text not null,
  scope text not null,                              -- 'tier:1': one contact list per tier (LinkedIn needs 300+ matched people too)
  urn text,                                         -- urn:li:dmpSegment:{id}
  people integer not null default 0,
  status text not null default 'building',          -- building | ready | failed
  error text,
  account_ids jsonb not null default '[]'::jsonb,   -- the accounts whose committees are in it
  created_at timestamptz not null default now(),
  unique (company_id, scope)
);
-- The rep's one-pager and business case for an account: drafted on the customer's own AI, approved, then downloaded.
create table if not exists abm_assets (
  id text primary key,
  company_id text not null,
  account_id text not null,
  kind text not null,                               -- onepager | business_case
  title text not null default '',
  blocks jsonb not null default '[]'::jsonb,        -- [{ id, kind: h1|h2|p|list, text }]
  proof_id text,
  status text not null default 'draft',             -- draft | approved
  draft_state text,                                 -- writing | waiting_ai | failed
  draft_error text,
  competitor_ok boolean not null default false,     -- a person said yes to naming a competitor
  approved_by text,
  approved_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  unique (company_id, account_id, kind)
);

-- ABM plan and flow: one document per company, the shape the screens use (lib/abm-flow.ts).
create table if not exists abm_flow (
  company_id text primary key,
  doc jsonb not null,
  version int not null default 1,
  updated_at timestamptz not null default now()
);

-- ---------------------------------------------------------------------------------------------------------------------
-- Personalised pages made here, hosted on the customer's subdomain.
create table if not exists abm_lp_pages (
  id text primary key,
  company_id text not null,
  slug text not null,
  status text not null default 'draft',             -- draft | live
  doc jsonb not null,                               -- lib/lp.ts LpPage
  version int not null default 1,
  updated_at timestamptz not null default now(),
  unique (company_id, slug)
);
-- One company's version of a page: its values per part, why, checks, and approval.
create table if not exists abm_lp_versions (
  page_id text not null,
  company_id text not null,
  account_id text not null,
  status text not null default 'draft',             -- writing | draft | approved | waiting | failed
  doc jsonb not null,                               -- lib/lp.ts LpVersion
  updated_at timestamptz not null default now(),
  primary key (page_id, account_id)
);
-- The customer's subdomain (e.g. go.theirsite.com), pointed at us with one CNAME record.
create table if not exists abm_lp_domains (
  company_id text primary key,
  host text not null unique,
  status text not null default 'waiting',           -- waiting (for the DNS record) | active | error
  cert text not null default 'none',                -- none | pending | issued | manual
  error text,
  checked_at timestamptz,
  created_at timestamptz not null default now()
);
-- '' = a subdomain we serve whole; '/resources' = pages at theirsite.com/resources/<slug>,
-- sent to us by the customer's own site (a reverse proxy), checked through it before going active.
alter table abm_lp_domains add column if not exists path text not null default '';
-- Form fills on hosted pages; sent on to HubSpot as contacts.
create table if not exists abm_lp_forms (
  id text primary key,
  company_id text not null,
  page_id text not null,
  account_id text,
  data jsonb not null,
  hubspot text not null default 'queued',           -- queued | sent | off | failed
  created_at timestamptz not null default now()
);
create index if not exists abm_lp_forms_company on abm_lp_forms (company_id, created_at desc);
-- What a live page serves, compiled on publish (page + versions + approved company pages + brand + token map),
-- read once into memory; live views don't touch the database.
create table if not exists abm_lp_snapshots (
  page_id text primary key,
  company_id text not null,
  host text,                                        -- the active subdomain when compiled (null = /lp/<id> only)
  slug text not null,
  stamp text not null,                              -- content hash; changes on every publish
  doc jsonb not null,                               -- pipeline/abm-lp/snapshot.ts Snapshot
  updated_at timestamptz not null default now()
);
create index if not exists abm_lp_snapshots_company on abm_lp_snapshots (company_id);
create index if not exists abm_lp_snapshots_slug on abm_lp_snapshots (slug);
-- Views and form fills per version, written in batches (pipeline/abm-lp/views.ts).
create table if not exists abm_lp_views (
  id bigserial primary key,
  company_id text not null,
  page_id text not null,
  version_id text not null,                         -- base | <version id> | company:<account id>
  would_be text,                                    -- the version a held-out visitor matched
  holdout boolean not null default false,
  account_id text,
  visitor text,                                     -- the first-party lpvid cookie id
  kind text not null default 'view',                -- view | form
  at timestamptz not null default now()
);
create index if not exists abm_lp_views_page on abm_lp_views (company_id, page_id, at desc);
-- Section depth: kind 'depth' rows, one per page view when the page is hidden (lib/lp-beacon.ts).
alter table abm_lp_views add column if not exists reach text;              -- the furthest section id seen
alter table abm_lp_views add column if not exists seen text[];             -- the section ids seen
alter table abm_lp_views add column if not exists booked boolean;          -- clicked a booking link
-- Company matched from a visitor's network for personalised pages: hashed key, a day at most.
create table if not exists abm_lp_ipcache (
  key text primary key,
  domain text,
  at timestamptz not null default now()
);

-- Fixed monthly running costs besides data (hosting, database, email), by name.
create table if not exists fixed_costs (
  name text primary key,
  usd_month numeric not null default 0,
  note text not null default '',
  sort int not null default 0,
  updated_at timestamptz not null default now()
);

-- Swipe files: what a paste in the app saved, waiting for the company's swipe file to
-- take it. The browser store pulls these in and deletes them, so the shared 'swipe' document is never written from two
-- places at once. Pictures live in file storage; only the key is here.
create table if not exists swipe_inbox (
  id text primary key,
  company_id text not null,
  item jsonb not null,
  created_at timestamptz not null default now()
);
create index if not exists swipe_inbox_company on swipe_inbox (company_id, created_at);

-- Every run says why it ran and what it found (Activity).
alter table ledger add column if not exists why text not null default '';    -- setup | monthly | weekly | triggered | asked | ''
alter table ledger add column if not exists note text not null default '';   -- what it found, in plain words (Activity)

create table if not exists competitor_snapshots (
  company_id text not null,
  market text not null,                            -- country name, e.g. 'India'
  domain text not null,
  period text not null,                            -- 'YYYY-MM'
  mine boolean not null default false,             -- the company's own site
  metrics jsonb not null default '{}'::jsonb,      -- traffic, nonbrand, brandShare, keywords, top10, refDomains, authority…
  keywords jsonb not null default '[]'::jsonb,     -- top ~400 by traffic: [{ k, sv, kd, cpc, pos, url, t, brand }]
  pages jsonb not null default '[]'::jsonb,        -- top pages by non-brand traffic
  cost_usd numeric not null default 0,
  why text not null default '',
  at timestamptz not null default now(),
  primary key (company_id, market, domain, period)
);
create index if not exists competitor_snapshots_company on competitor_snapshots (company_id, period desc);

-- Which tracked competitors' pages sit above us for each keyword (feeds the "a competitor page moved above you" trigger).
alter table rank_checks add column if not exists above jsonb not null default '[]'::jsonb;   -- [{ domain, url, pos }]

-- Ask AI (per agent) and Ask CMO ('cmo'). The read: our numbers + the bets the customer's own AI wrote.
create table if not exists ask_reads (
  company_id text not null,
  agent text not null,                             -- search | social | outbound | cmo …
  read jsonb not null default '{}'::jsonb,         -- { numbers, bets, notNow, firstMoves, writtenAt }
  status text not null default 'done',             -- writing | done | waiting_ai | failed
  error text,
  at timestamptz not null default now(),
  primary key (company_id, agent)
);
-- One conversation per agent per company (the team shares it).
create table if not exists ask_threads (
  company_id text not null,
  agent text not null,
  messages jsonb not null default '[]'::jsonb,     -- [{ id, role: me|ai, text, by?, used?, actions?, at, pending? }]
  updated_at timestamptz not null default now(),
  primary key (company_id, agent)
);
-- To-do cards in Board › Your turn: a suggested change with its reasoning (what we saw, why it matters, what we
-- suggest, if yes, if no). From the weekly check, a triggered competitor read, or Ask AI on your say-so.
create table if not exists todo_cards (
  id text primary key,
  company_id text not null,
  agent text not null default 'search',
  kind text not null default 'change',             -- change | yes (needs your yes)
  title text not null,
  reasoning jsonb not null default '{}'::jsonb,    -- { saw, matters, suggest, ifYes, ifNo, source, href }
  action jsonb,                                    -- what "yes" does: { kind, args }
  status text not null default 'open',             -- open | done | dismissed
  source text not null default '',                 -- weekly | triggered | ask
  ref text not null default '',                    -- de-duplication key
  created_at timestamptz not null default now(),
  decided_at timestamptz,
  decided_by text
);
create index if not exists todo_cards_company on todo_cards (company_id, status, created_at desc);
create unique index if not exists todo_cards_ref on todo_cards (company_id, ref) where ref <> '';

-- Progress of a long run (competitor refresh, the Ask AI read), step by step, for the screens' checklists.
create table if not exists run_progress (
  company_id text not null,
  kind text not null,                              -- competitors | read
  steps jsonb not null default '[]'::jsonb,        -- [{ label, done }]
  status text not null default 'running',          -- running | done | failed
  started_at timestamptz not null default now(),
  finished_at timestamptz,
  primary key (company_id, kind)
);

-- LinkedIn competitor read. Each tracked site's company page (found from its domain) and its recent posts, once
-- a month, for LinkedIn › Ask AI and Ask CMO.
create table if not exists linkedin_snapshots (
  company_id text not null,
  domain text not null,
  period text not null,                            -- 'YYYY-MM'
  mine boolean not null default false,
  page_url text,                                   -- their LinkedIn company page (null = not found)
  metrics jsonb not null default '{}'::jsonb,      -- followers, posts, perWeek, avgEng, engPer1k, formats
  posts jsonb not null default '[]'::jsonb,        -- [{ text, url, at, format, likes, comments, shares }]
  cost_usd numeric not null default 0,
  why text not null default '',
  at timestamptz not null default now(),
  primary key (company_id, domain, period)
);

-- Schedules each company controls (Activity › Schedules). One row per company and schedule key; missing rows
-- use the defaults in pipeline/schedules/engine.ts. The worker checks what's due every 15 minutes.
create table if not exists schedules (
  company_id text not null,
  key text not null,                               -- e.g. search.competitor_refresh
  enabled boolean not null default true,
  cadence jsonb,                                   -- { every, weekday, nth, time, tz }; null = the default
  max_per_month int,                               -- rules (triggered re-reads): at most this many a month
  locked boolean not null default false,           -- set by GTM Engineers: the customer can't change it
  skip_next boolean not null default false,
  next_at timestamptz,
  last_at timestamptz,
  last_status text,                                -- done | nothing | failed | out_of_credits | skipped
  last_note text,
  attempts int not null default 0,                 -- failed tries of the current run (one retry, then wait for the next)
  updated_by text,
  updated_at timestamptz not null default now(),
  primary key (company_id, key)
);
alter table workspaces add column if not exists tz text;          -- the company's time zone (from the browser), e.g. America/New_York
-- Schedules people add (several of a type: watch one competitor, a rank check for another market…).
alter table schedules add column if not exists type text;               -- the added schedule's type; null = a built-in
alter table schedules add column if not exists params jsonb not null default '{}'::jsonb;
alter table schedules add column if not exists title text;
alter table schedules add column if not exists added_by text;

-- ---------------------------------------------------------------------------------------------------------------------
-- 1:1 ads: a master design and a finished ad per target company.
create table if not exists abm_ad_masters (
  id text primary key,
  company_id text not null,
  doc jsonb not null,                               -- lib/abm-ad.ts AdMaster
  updated_at timestamptz not null default now()
);
create table if not exists abm_ad_versions (
  master_id text not null,
  company_id text not null,
  account_id text not null,
  status text not null default 'draft',             -- writing | draft | approved | waiting | failed
  doc jsonb not null,                               -- lib/abm-ad.ts AdVersion
  updated_at timestamptz not null default now(),
  primary key (master_id, account_id)
);

-- ---------------------------------------------------------------------------------------------------------------------
-- Outbound sending: the customer's own sending tool (Instantly first) does all sending and warm-up;
-- we push approved leads in and read every event back. Keys live in client_secrets (INSTANTLY_API_KEY), never here.
-- Campaigns we created in their tool, with the settings we set (the talk's defaults, each changeable).
create table if not exists outbound_campaigns (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  app text not null,                                 -- instantly | smartlead
  external_id text not null,                         -- the campaign id in their tool
  name text not null,
  settings jsonb not null default '{}',              -- what we sent: schedule, steps, tracking off, caps …
  created_at timestamptz not null default now(),
  unique (workspace_id, app, external_id)
);
-- What a push into their tool did per person: their lead id, so events map back to our row.
alter table sends add column if not exists external_lead_id text;
alter table sends add column if not exists workspace_id uuid;
-- Every event their tool reports (webhook first, a 15-minute poll of its delivery log as backup). One row per event id.
create table if not exists outbound_events (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  app text not null,
  external_id text,                                  -- their event id, when they give one (dedupes webhook + poll)
  kind text not null,                                -- sent | reply | bounce | auto_reply | opt_out | interest | account_error | campaign_done | other
  campaign_id text,                                  -- their campaign id
  email text,                                        -- the lead
  mailbox text,                                      -- the sending mailbox
  step int,
  variant int,
  send_id uuid references sends on delete set null,  -- our send, when the lead maps back
  at timestamptz not null default now(),
  payload jsonb not null default '{}',
  received_at timestamptz not null default now()
);
create unique index if not exists outbound_events_ext on outbound_events (workspace_id, app, external_id) where external_id is not null;
create index if not exists outbound_events_ws on outbound_events (workspace_id, at desc);
-- Email finding order per workspace: Automatic (we order, cheapest per email found first) or the customer's own
-- order of named providers, their verifier, catch-all check, role and free-mail filters, re-check age and per-contact cap.
create table if not exists outbound_waterfall (
  workspace_id uuid primary key references workspaces on delete cascade,
  prefs jsonb not null default '{}',
  updated_at timestamptz not null default now()
);

-- Waterfall types beyond work email: the default provider order per workspace, per agent and type.
create table if not exists waterfall_prefs (
  workspace_id uuid not null references workspaces on delete cascade,
  agent text not null default 'outbound',
  type text not null,
  prefs jsonb not null default '{}',
  updated_at timestamptz not null default now(),
  primary key (workspace_id, agent, type)
);

-- ---- Outbound: offers, proof, campaign plans with variants, full emails ---------------------------
create table if not exists outbound_offers (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  icp text,                                          -- which ICP it's for
  type text not null,                                -- asset | front_end | free_sample
  promise text not null,                             -- the outcome in the buyer's words
  asset_url text,
  answers jsonb not null default '{}',               -- the talk's three questions (+ guarantee)
  offer_score int, market_score int,
  created_at timestamptz not null default now(), updated_at timestamptz not null default now()
);
create table if not exists outbound_proof (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  client text not null, result text not null, timeframe text,
  kind text,                                         -- type of company, used when the client can't be named
  ok_to_name boolean not null default false,         -- a client is named in copy only with this yes
  created_at timestamptz not null default now()
);
create table if not exists campaign_plans (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  scope text not null,                               -- play:<id> or table:<id>
  name text not null,
  offer_id uuid references outbound_offers on delete set null,
  thesis text not null default '',
  status text not null default 'writing',            -- writing | draft | approved | on_hold | failed
  note text,                                         -- the reviewer's "ask for changes"
  error text,
  samples jsonb not null default '[]',
  approved_at timestamptz,
  created_at timestamptz not null default now(), updated_at timestamptz not null default now(),
  unique (workspace_id, scope)
);
create table if not exists campaign_variants (
  id uuid primary key default gen_random_uuid(),
  plan_id uuid not null references campaign_plans on delete cascade,
  key text not null,                                 -- A, B, C, D
  framework int not null,
  offer_id uuid references outbound_offers on delete set null,
  cta text not null default 'soft',
  sets jsonb not null default '{}',                  -- spintax per repeated part
  cta_kinds jsonb not null default '{}',             -- each ask version judged soft or hard
  status text not null default 'on',                 -- on | stopped
  why_stopped text,
  position int not null default 0,
  unique (plan_id, key)
);
create table if not exists outbound_emails (
  id uuid primary key default gen_random_uuid(),
  plan_id uuid not null references campaign_plans on delete cascade,
  table_id uuid not null references tables on delete cascade,
  row_id uuid not null unique references rows on delete cascade,
  variant text not null,
  picks jsonb not null default '{}',                 -- which version of each part, balanced
  subject text, body text, followup text,
  parts jsonb,                                       -- resolved parts, for re-checks after edits
  words int,
  checks jsonb not null default '[]',
  tries int not null default 0,
  status text not null default 'writing',            -- writing | ready | on_hold | failed
  edited boolean not null default false,
  created_at timestamptz not null default now(), updated_at timestamptz not null default now()
);
create index if not exists outbound_emails_plan on outbound_emails (plan_id, status);
alter table sends add column if not exists subject text;
alter table sends add column if not exists body text;
alter table sends add column if not exists followup text;
alter table sends add column if not exists variant text;
alter table sends add column if not exists plan_id uuid;

-- ---- Outbound: rules, replies, ramps, ICPs, bookings ---------------------------------------------------------------------------
-- The talk's rules as cards. Each card fires once per key; automatic ones carry their undo.
create table if not exists outbound_cards (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  rule text not null, key text not null,
  title text not null, why text not null, next text,            -- what fired, why, what one click does
  action jsonb,                                                  -- {kind, ...} for the one click
  auto boolean not null default false,                           -- already done by us (with undo)
  undo jsonb,
  status text not null default 'open',                           -- open | done | dismissed | undone
  created_at timestamptz not null default now(), resolved_at timestamptz,
  unique (workspace_id, rule, key)
);
create table if not exists outbound_rule_settings (
  workspace_id uuid primary key references workspaces on delete cascade,
  vals jsonb not null default '{}',                              -- thresholds and working hours
  updated_at timestamptz not null default now()
);
-- Every reply, with intent, the draft and the clock.
create table if not exists outbound_replies (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  app text not null, external_id text not null,                  -- their email id (what we answer)
  thread_id text, mailbox text, email text not null, name text, company text, title text,
  campaign_id text, send_id uuid references sends on delete set null,
  subject text, body text,
  intent text, reason text, intent_by text not null default 'ai', -- ai | person
  status text not null default 'open',                           -- open | snoozed | closed | answered
  snooze_until date, named_email text,                           -- wrong person: who they named
  draft text, answer text,
  received_at timestamptz not null default now(), alerted_at timestamptz, late_alert_at timestamptz, answered_at timestamptz,
  created_at timestamptz not null default now(),
  unique (workspace_id, app, external_id)
);
create index if not exists outbound_replies_open on outbound_replies (workspace_id, status, received_at);
-- One editable ramp per mailbox group, and what it did each day (with undo).
create table if not exists outbound_ramp (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null, mailboxes text[] not null default '{}',
  start_date date not null default current_date,
  warmup_days int not null default 15, start_cap int not null default 5, step int not null default 1, target int not null default 15,
  reserve text[] not null default '{}',                          -- warm, never cold-send
  paused boolean not null default false, skip_until date,
  created_at timestamptz not null default now()
);
create table if not exists outbound_ramp_log (
  id uuid primary key default gen_random_uuid(),
  ramp_id uuid not null references outbound_ramp on delete cascade,
  day date not null, from_cap int, to_cap int not null, reason text not null, undone boolean not null default false,
  created_at timestamptz not null default now(),
  unique (ramp_id, day, reason)
);
create table if not exists outbound_domains (
  workspace_id uuid not null references workspaces on delete cascade,
  domain text not null, checks jsonb not null default '{}', ok boolean, checked_at timestamptz,
  primary key (workspace_id, domain)
);
-- Several ICPs, closed-won deals, segments.
create table if not exists outbound_icps (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null, fields jsonb not null default '{}', archived boolean not null default false, position int not null default 0,
  created_at timestamptz not null default now(), updated_at timestamptz not null default now()
);
create table if not exists outbound_deals (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  company text, domain text, industry text, employees int, country text, amount numeric, title text, won_at date, data jsonb not null default '{}',
  created_at timestamptz not null default now()
);
create table if not exists outbound_segments (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  icp_id uuid references outbound_icps on delete cascade,
  name text not null, filters jsonb not null default '{}', why text,
  companies int, contacts int, counted_at timestamptz,
  picked boolean not null default false, position int not null default 0,
  created_at timestamptz not null default now()
);
-- Bookings, their reminders, show rate.
create table if not exists outbound_bookings (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  source text not null, external_id text not null,              -- calendly | cal | google | manual
  email text not null, name text, starts_at timestamptz not null,
  status text not null default 'booked',                        -- booked | cancelled | showed | no_show
  reply_id uuid references outbound_replies on delete set null,
  created_at timestamptz not null default now(),
  unique (workspace_id, source, external_id)
);
-- The company the person typed on the booking form (Calendly / Cal.com), so a booking from a personal
-- address can still be matched to an account.
alter table outbound_bookings add column if not exists company text;
create table if not exists outbound_reminders (
  id uuid primary key default gen_random_uuid(),
  booking_id uuid not null references outbound_bookings on delete cascade,
  kind text not null, due_at timestamptz not null, sent_at timestamptz, status text not null default 'due',  -- due | sent | cancelled
  unique (booking_id, kind)
);
alter table outbound_offers add column if not exists icp_id uuid references outbound_icps on delete set null;
alter table campaign_plans add column if not exists icp_id uuid references outbound_icps on delete set null;
alter table campaign_plans add column if not exists segment_id uuid references outbound_segments on delete set null;

-- ---- Social engager plays: caps per company, who we've already taken, which posts we've read ------
create table if not exists engager_caps (
  workspace_id uuid primary key references workspaces on delete cascade,
  enabled boolean not null default true,
  max_people_day int not null default 200,          -- new people a day across every engager play
  max_usd_day numeric not null default 10,          -- our data cost a day for those plays (reading posts, judging, emails)
  max_accounts int not null default 100,            -- watched accounts per play
  updated_by text, updated_at timestamptz not null default now()
);
create table if not exists engager_seen (
  workspace_id uuid not null references workspaces on delete cascade,
  profile_url text not null,
  play_id uuid, platform text not null,
  first_seen timestamptz not null default now(),
  primary key (workspace_id, profile_url)
);
create index if not exists engager_seen_day on engager_seen (workspace_id, first_seen);
create table if not exists engager_posts (
  play_id uuid not null, post_id text not null, account text, read_at timestamptz not null default now(),
  primary key (play_id, post_id)
);

-- Saved table views: a filter, a sort and hidden columns, named, per table.
create table if not exists table_views (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  name text not null,
  spec jsonb not null default '{}',
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists table_views_table on table_views (table_id);

-- Rows in, actions out.
create table if not exists table_keys (
  table_id uuid primary key references tables on delete cascade,
  token text not null unique,
  created_at timestamptz not null default now()
);
create table if not exists table_sources (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  kind text not null,                      -- search | maps | jobs | crm
  params jsonb not null default '{}',
  every text not null default 'once',      -- once | daily | weekly
  paused boolean not null default false,
  next_at timestamptz,
  last_at timestamptz,
  last_note text,
  created_at timestamptz not null default now()
);
create index if not exists table_sources_due on table_sources (next_at) where not paused;
create table if not exists ad_audience_members (
  workspace_id uuid not null references workspaces on delete cascade,
  platform text not null,                  -- meta | google | linkedin
  audience text not null,
  email text not null,
  table_id uuid,
  row_id uuid,
  added_at timestamptz not null default now(),
  primary key (workspace_id, platform, audience, email)
);

-- Upkeep: a cell's earlier values when a re-run changes them.
alter table cells add column if not exists prev_status text;   -- the status before the latest re-run was queued
alter table cells add column if not exists locked boolean not null default false;   -- Lock cell: runs skip it
alter table rows add column if not exists archived_at timestamptz;   -- Archive row: hidden unless Show › Archived
create table if not exists cell_history (
  row_id uuid not null references rows on delete cascade,
  column_id uuid not null references columns on delete cascade,
  value jsonb,
  replaced_at timestamptz not null default now()
);
create index if not exists cell_history_cell on cell_history (row_id, column_id, replaced_at desc);

-- Table tools: comments with @mentions, a read-only share link, templates.
create table if not exists table_comments (
  id uuid primary key default gen_random_uuid(),
  table_id uuid not null references tables on delete cascade,
  row_id uuid not null references rows on delete cascade,
  column_key text,
  author text not null,
  body text not null,
  mentions text[] not null default '{}',
  created_at timestamptz not null default now(),
  resolved_at timestamptz
);
create index if not exists table_comments_row on table_comments (table_id, row_id);
alter table table_comments add column if not exists notified text[] not null default '{}';   -- who was told, and how
create table if not exists table_shares (
  table_id uuid primary key references tables on delete cascade,
  token text not null unique,
  created_by text,
  created_at timestamptz not null default now()
);
create table if not exists table_templates (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  name text not null,
  columns jsonb not null default '[]',
  created_by text,
  created_at timestamptz not null default now()
);

-- Our company index: companies seen before, kept once and shared across customers (people never).
create table if not exists company_index (
  domain text primary key,
  name text not null default '',
  industry text,
  employees integer,
  country text,
  linkedin_url text,
  seen integer not null default 1,
  updated_at timestamptz not null default now()
);
create index if not exists company_index_industry on company_index (industry);

-- Plan a list: an offer broken down, the market sized and a mode picked, then the sources where these buyers are
-- listed (directories, associations, maps, shared databases), each pulled into one table.
create table if not exists list_plans (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  offer text not null,
  icp_id uuid references outbound_icps on delete set null,
  breakdown jsonb not null default '{}',
  market jsonb not null default '{}',
  sources jsonb not null default '[]',
  table_id uuid references tables on delete set null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists list_plans_ws on list_plans (workspace_id, created_at desc);
-- Plan a list: the fit criteria and 1% sample, suggested fact columns, the two people paths.
alter table list_plans add column if not exists steps jsonb not null default '{}';

-- Plan a list: the running loop.
-- Which segment a send came from: a saved view of its table, or the play's Audiences segment.
alter table sends add column if not exists segment text;           -- its name, as shown on Results
alter table sends add column if not exists segment_ref text;       -- view:<id> | aud:<id>
-- A segment whose sending is paused (PCPL over the broken limit): its rows are held back at send, with undo.
create table if not exists outbound_paused (
  workspace_id uuid not null references workspaces on delete cascade,
  ref text not null, name text, why text,
  created_at timestamptz not null default now(),
  primary key (workspace_id, ref)
);
-- New contacts mined from replies (wrong person, left the company, out of office naming someone).
create table if not exists outbound_reply_contacts (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  reply_id uuid not null references outbound_replies on delete cascade,
  status text not null,                                          -- proposed | added | none | known | in_review | in_thread (one message per person)
  name text, email text, title text, company text, why text,
  play_id uuid, table_id uuid, row_id uuid, entity_id uuid,
  created_at timestamptz not null default now(),
  unique (reply_id)
);
create index if not exists outbound_reply_contacts_ws on outbound_reply_contacts (workspace_id, created_at desc);

-- Plan a list: "Find 200 more like these" on a good segment. One row per batch, so Undo can take the
-- added rows back (their rows carry source 'more:<id>') while nothing has been sent to them.
create table if not exists outbound_more (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  ref text not null,                                             -- view:<id> (the segment)
  table_id uuid not null,
  added int not null default 0, already int not null default 0, blocked int not null default 0,
  credits int not null default 0, next_offset int,
  plan_id uuid, sources_before jsonb, sources_after jsonb,       -- a planned list: its sources put back on Undo
  status text not null default 'done',                           -- done | undone
  created_at timestamptz not null default now()
);
create index if not exists outbound_more_ws on outbound_more (workspace_id, ref, created_at desc);
-- Play requests: a customer asks for a play; whoever runs the app builds it and pushes it to their Ready
-- plays. The customer sees their own on the Plays page.
create table if not exists play_requests (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references workspaces on delete cascade,
  agent text not null default 'outbound',                       -- outbound | abm
  text text not null,
  by_email text,
  status text not null default 'open',                          -- open | building | done
  play_id text,                                                  -- the play it became, when done
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists play_requests_ws on play_requests (workspace_id, created_at desc);

-- ---- Plan a list: shared sources and benchmarks across workspaces ---------------------------------
-- Anonymous on purpose: no workspace id, company, contact, email, reply or offer text. `who` is a salted hash of
-- (workspace, market, source) so a workspace counts once per source and its rows can't be joined to each other.
-- `market` is industry|country(|state); `source_key` is a public page's host+path, or 'maps' / 'database'.
-- Nothing is shown until 3+ other workspaces contributed. `seed` rows are test data (mock providers only).
create table if not exists shared_sources (
  market text not null,
  source_key text not null,
  who text not null,
  kind text not null,                                -- directory | maps | database
  url text,                                          -- the public page (directories and registries only)
  name text,                                         -- its public title
  pulls int not null default 0,
  rows_found int not null default 0,
  with_site int not null default 0,
  emailed int not null default 0,
  leads int not null default 0,
  bounces int not null default 0,
  seed boolean not null default false,
  updated_at timestamptz not null default now(),
  primary key (market, source_key, who)
);
create table if not exists shared_benchmarks (
  market text not null,
  who text not null,
  emailed int not null default 0,
  replies int not null default 0,
  leads int not null default 0,
  bounces int not null default 0,
  seed boolean not null default false,
  updated_at timestamptz not null default now(),
  primary key (market, who)
);

-- Saved AI and saved steps. An AI keeps its prompt, named outputs
-- and whether it searches the web; columns using it point at it (config.saved_id), so one edit changes every column. A
-- step keeps several columns (spec.columns) and the columns they read from outside (spec.inputs); using it adds copies.
create table if not exists saved_items (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null,
  kind text not null,                   -- ai | step
  name text not null,
  prompt text,
  outputs jsonb not null default '[]',  -- [{ name, type: text | number | yesno }]
  web boolean not null default false,
  spec jsonb,
  created_by text,
  version int not null default 1,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists saved_items_ws on saved_items (workspace_id, kind);
-- Saved AI documents and look-ups, drafts and trash.
alter table saved_items add column if not exists docs jsonb not null default '[]';     -- [{ name, text }] the AI reads
alter table saved_items add column if not exists tools jsonb not null default '{}';    -- { table: { table_id, there, by }, crm: true }
alter table saved_items add column if not exists status text not null default 'live'; -- draft | live (steps)
alter table saved_items add column if not exists deleted_at timestamptz;
alter table saved_items add column if not exists meta jsonb not null default '{}';   -- agents: description, input labels and required, examples, starred
-- Recipes in edit mode: the draft (name, description, spec, test rows); null when none.
alter table saved_items add column if not exists draft jsonb;

-- Tables home: favourites, recently opened, and a trash kept 30 days.
alter table tables add column if not exists favorite boolean not null default false;
alter table tables add column if not exists opened_at timestamptz;
alter table tables add column if not exists deleted_at timestamptz;
alter table tables add column if not exists workbook text;   -- Workbooks: tables grouped in a named folder

-- Your own accounts: tools the customer connects with their own API key —
-- HeyReach, lemlist, Attio, Luma. Sealed (AES-256-GCM); only the last four characters ever leave the server.
create table if not exists own_accounts (
  workspace_id uuid not null,
  app text not null,
  sealed text not null,
  last4 text not null,
  label text,
  checked_at timestamptz,
  status text not null default 'ok',
  created_at timestamptz not null default now(),
  primary key (workspace_id, app)
);

-- Workspace API keys: other tools read and fill tables through /api/v1 with a key. Only a hash is kept;
-- the key is shown once. Role read = list and read; edit = also add rows and run columns.
create table if not exists api_keys (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null,
  name text not null,
  role text not null default 'read',
  prefix text not null,
  hash text not null unique,
  expires_at timestamptz,
  revoked_at timestamptz,
  last_used_at timestamptz,
  created_by text,
  created_at timestamptz not null default now()
);
create index if not exists api_keys_ws on api_keys (workspace_id);

-- LinkedIn tools in Review & send: a send to HeyReach or lemlist is kept like an email send; LinkedIn
-- sends may have no email.
alter table sends add column if not exists linkedin_url text;
alter table sends alter column email drop not null;

-- Several accounts per tool: each own account has an id and a name; a column picks one.
alter table own_accounts drop constraint if exists own_accounts_pkey;
alter table own_accounts add column if not exists id uuid not null default gen_random_uuid();
alter table own_accounts add column if not exists name text not null default 'Main';
create unique index if not exists own_accounts_name on own_accounts (workspace_id, app, name);

-- AI context: pieces of information about the business (title, icon, Markdown), reused in tables.
-- source: manual | icp (ICP Generator) | website (Website Context Generator).
create table if not exists ai_contexts (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null,
  title text not null,
  icon text,
  body text not null default '',
  source text not null default 'manual',
  created_by text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists ai_contexts_ws on ai_contexts (workspace_id, updated_at desc);

-- Organization: workspaces made from one another share an org; its name and
-- logo show in Settings. org_id null = the workspace is its own org.
alter table workspaces add column if not exists org_id uuid;
alter table workspaces add column if not exists org_name text;
alter table workspaces add column if not exists org_logo text;
-- Who added each own account.
alter table own_accounts add column if not exists created_by text;

-- Nothing spends without a yes: schedules start off; the app asks before turning one on. Engager plays start off, capped at $2 a day and 50 people.
alter table schedules alter column enabled set default false;
alter table engager_caps alter column enabled set default false;
alter table engager_caps alter column max_usd_day set default 2;
alter table engager_caps alter column max_people_day set default 50;

-- LinkedIn, who and posting: who a connection is (LinkedIn: the member's name, photo, profile link and the company pages they run),
-- read back after it connects; and per-tool choices (LinkedIn: post_as = the person or organization urn posts go out as).
alter table connections add column if not exists account_info jsonb;
alter table connections add column if not exists account_info_at timestamptz;
alter table connections add column if not exists prefs jsonb not null default '{}';
-- Real LinkedIn posting: one row per post the worker publishes, so a post never goes out twice (two ticks, a
-- lost save of the workspace doc). status: posting | posted | failed.
create table if not exists social_publishes (
  company_id text not null,
  post_id text not null,
  status text not null default 'posting',
  author_urn text,
  post_urn text,
  post_url text,
  error text,
  attempts integer not null default 1,
  at timestamptz not null default now(),
  primary key (company_id, post_id)
);

-- Several LinkedIn accounts per workspace. Each teammate (LinkedIn › People, lib/gtm.tsx people) connects their
-- own LinkedIn through Nango, tagged slot `li:<person>`; the founder ('profile') stays on the
-- connections row above. status: invited | initiated | active | expired | failed | revoked | inactive.
create table if not exists linkedin_people (
  company_id uuid not null references workspaces on delete cascade,
  person_id text not null,
  name text not null default '',
  account_id text,
  status text not null default 'invited',
  account_info jsonb,
  account_info_at timestamptz,
  connected_at timestamptz,
  last_checked_at timestamptz,
  last_error text,
  invited_by text not null default '',
  primary key (company_id, person_id)
);
create index if not exists linkedin_people_account on linkedin_people (account_id);
-- Connect links: a teammate opens one without signing in to the app. Only the token's SHA-256 is kept; 7 days; can be stopped.
create table if not exists linkedin_invites (
  id text primary key,
  token_hash text not null unique,
  company_id uuid not null references workspaces on delete cascade,
  person_id text not null,
  person_name text not null default '',
  invited_by text not null default '',
  created_at timestamptz not null default now(),
  expires_at timestamptz not null,
  revoked_at timestamptz,
  used_at timestamptz
);
create index if not exists linkedin_invites_company on linkedin_invites (company_id, person_id);

-- =====================================================================================================================
-- The GTM warehouse. Its own schema `wh`, apart from the app's tables. Every row carries company_id. Big tables
-- (metrics_daily, events) are split by month with our own job (Supabase dropped TimescaleDB in PG17; pg_partman isn't
-- confirmed there). Reads by agents / Ask AI go through the wh_reader role with row-level security on.
-- =====================================================================================================================
create schema if not exists wh;

-- One row per company per source: where its sync is up to.
create table if not exists wh.sources (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  source text not null,                               -- search_console | hubspot | salesforce | linkedin_ads | …
  connection text,                                    -- connection id at the sync tool (Nango), if any
  cursor jsonb not null default '{}',                 -- where it left off (per object)
  history_from date,                                  -- how far back the first load goes
  status text not null default 'new',                 -- new | loading_history | ok | failing | paused
  last_sync_at timestamptz, last_rows int, last_error text, next_run_at timestamptz,
  enabled boolean not null default true,
  created_at timestamptz not null default now(),
  primary key (company_id, source)
);

create table if not exists wh.sync_runs (
  id bigserial primary key,
  company_id uuid not null references pipeline.workspaces on delete cascade,
  source text not null,
  started_at timestamptz not null default now(), finished_at timestamptz,
  rows_in int not null default 0, status text not null default 'running', error text
);
create index if not exists sync_runs_co on wh.sync_runs (company_id, source, started_at desc);

-- Exactly what a tool returned, so we can rebuild without asking it again.
create table if not exists wh.raw (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  source text not null, object text not null, external_id text not null,
  data jsonb not null, hash text not null, synced_at timestamptz not null default now(),
  primary key (company_id, source, object, external_id)
);

-- Which outside record is which of ours (entities = accounts and people, shared with Outbound).
create table if not exists wh.identity (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  source text not null, external_id text not null,
  entity_id uuid not null references pipeline.entities on delete cascade,
  matched_by text not null default 'domain',          -- domain | email | manual
  primary key (company_id, source, external_id)
);
create index if not exists identity_entity on wh.identity (entity_id);

create table if not exists wh.deals (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  id uuid not null default gen_random_uuid(),
  source text not null, external_id text not null,
  account_id uuid references pipeline.entities on delete set null,
  name text, stage text, amount numeric, currency text,
  created_at timestamptz, closed_at timestamptz, won boolean,
  heard_about text,                                   -- "How did you hear about us", when the CRM has it (decision: attribution)
  updated_at timestamptz not null default now(),
  primary key (company_id, id), unique (company_id, source, external_id)
);

create table if not exists wh.content (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  id uuid not null default gen_random_uuid(),
  kind text not null,                                 -- page | post | issue | email | ad
  url text, title text, published_at timestamptz, agent text, ref text,
  primary key (company_id, id)
);
create unique index if not exists content_url on wh.content (company_id, url) where url is not null;

-- One number per day per thing. Split by month.
create table if not exists wh.metrics_daily (
  company_id uuid not null,
  day date not null,
  source text not null, metric text not null,
  dims jsonb not null default '{}', dims_key text not null default '',
  value numeric not null,
  primary key (company_id, day, source, metric, dims_key)
) partition by range (day);

-- Everything that happens, once. Split by month.
create table if not exists wh.events (
  company_id uuid not null,
  at timestamptz not null,
  kind text not null,                                 -- email_sent | reply | meeting | visit | post_published | deal_won | …
  source text not null, external_id text not null,
  account_id uuid, person_id uuid, content_id uuid, deal_id uuid,
  props jsonb not null default '{}',
  primary key (company_id, source, external_id, at)
) partition by range (at);

create table if not exists wh.attribution (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  deal_id uuid not null, channel text not null, content_id uuid, campaign text,
  model text not null,                                -- first | last | linear
  weight numeric not null, computed_at timestamptz not null default now()
);
create index if not exists attribution_deal on wh.attribution (company_id, deal_id);

create table if not exists wh.learnings (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  id uuid not null default gen_random_uuid(),
  agent text not null, statement text not null,
  evidence jsonb not null default '{}',               -- the numbers behind it, with links
  applies_to jsonb not null default '{}',             -- channel, audience, topic
  confidence numeric, status text not null default 'new',   -- new | kept | wrong | retired
  created_at timestamptz not null default now(),
  primary key (company_id, id)
);
-- Search by meaning when pgvector is available (it is on Supabase; local test databases may not have it).
do $$ begin
  begin create extension if not exists vector; exception when others then null; end;
  if exists (select 1 from pg_type where typname = 'vector')
     and not exists (select 1 from information_schema.columns where table_schema = 'wh' and table_name = 'learnings' and column_name = 'embedding') then
    execute 'alter table wh.learnings add column embedding vector(1536)';
  end if;
end $$;

-- Monthly partitions: from 25 months back to 3 months ahead; the worker calls this monthly too. 25, not 18:
-- the ad connectors read 24 months of history, and a row with no partition fails its whole chunk.
create or replace function wh.ensure_partitions(back_months int default 25, ahead_months int default 3) returns int language plpgsql as $$
declare m date; n int := 0; nm text;
begin
  for m in select generate_series(date_trunc('month', now()) - make_interval(months => back_months), date_trunc('month', now()) + make_interval(months => ahead_months), interval '1 month')::date loop
    nm := to_char(m, 'YYYY_MM');
    if to_regclass('wh.metrics_daily_' || nm) is null then
      execute format('create table wh.%I partition of wh.metrics_daily for values from (%L) to (%L)', 'metrics_daily_' || nm, m, (m + interval '1 month')::date);
      execute format('create index on wh.%I (company_id, source, metric, day)', 'metrics_daily_' || nm); n := n + 1;
    end if;
    if to_regclass('wh.events_' || nm) is null then
      execute format('create table wh.%I partition of wh.events for values from (%L) to (%L)', 'events_' || nm, m, (m + interval '1 month')::date);
      execute format('create index on wh.%I (company_id, kind, at)', 'events_' || nm);
      execute format('create index on wh.%I (company_id, account_id) where account_id is not null', 'events_' || nm); n := n + 1;
    end if;
  end loop;
  return n;
end $$;
-- One run at a time per source via a lease on the row (an advisory lock taken on one pooled connection and
-- released on another never let go).
alter table wh.sources add column if not exists lease_until timestamptz;
select wh.ensure_partitions();

-- Company walls for reads: agents and Ask AI read through wh_reader, which only sees the company set for the session
-- (set local app.company_id). The app's own account writes (syncs) and isn't used for these reads.
do $$ begin
  if not exists (select 1 from pg_roles where rolname = 'wh_reader') then create role wh_reader nologin; end if;
exception when others then null; end $$;
-- On Supabase the app's account isn't a superuser: it must be a member to switch into wh_reader (set local role).
do $$ begin execute format('grant wh_reader to %I', current_user); exception when others then null; end $$;
do $$ declare t text; begin
  foreach t in array array['sources','sync_runs','raw','identity','deals','content','metrics_daily','events','attribution','learnings'] loop
    execute format('alter table wh.%I enable row level security', t);
    if not exists (select 1 from pg_policies where schemaname = 'wh' and tablename = t and policyname = 'company_only') then
      execute format($p$create policy company_only on wh.%I for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid)$p$, t);
    end if;
  end loop;
exception when others then null; end $$;
do $$ begin
  grant usage on schema wh to wh_reader;
  grant select on all tables in schema wh to wh_reader;
  alter default privileges in schema wh grant select on tables to wh_reader;
exception when others then null; end $$;

-- Daily competitor change alerts. One row per competitor a company switched alerts on for (the switch, and the
-- last snapshot: the home page's hero, the pricing page's plans, the sitemap's addresses), and the changes found.
create table if not exists competitor_watch (
  company_id text not null,
  domain text not null,
  alerts boolean not null default false,           -- the "Daily alerts" switch on Competitors
  pricing_url text,                                -- found once (sitemap, a link on the home page, or /pricing)
  home jsonb,                                      -- { headline, subhead, cta }
  pricing jsonb,                                   -- { plans: [{ name, price, features }], prices, text }
  urls text[],                                     -- the sitemap's addresses, normalised (x.com/blog/a)
  checked_at timestamptz,
  last_status text,
  last_note text,
  updated_at timestamptz not null default now(),
  primary key (company_id, domain)
);
create table if not exists competitor_changes (
  id bigserial primary key,
  company_id text not null,
  domain text not null,
  kind text not null,                              -- pricing | page | home | removed
  text text not null,
  before text,
  after text,
  url text,
  at timestamptz not null default now(),
  seen_at timestamptz
);
create index if not exists competitor_changes_company on competitor_changes (company_id, at desc);

-- The proof library (Company › Brand › Proof). One row per item; doc = lib/lp-proof.ts ProofItem.
-- Only approved items with a source link are used on pages.
create table if not exists abm_proof (
  company_id text not null,
  id text not null,
  kind text not null,                               -- case | logo | quote | stat | asset
  approved boolean not null default false,
  doc jsonb not null,
  updated_at timestamptz not null default now(),
  primary key (company_id, id)
);
-- Ebooks with editions (lib/lp-ebook.ts), and each one's published editions: reader HTML + the PDF's file key, compiled
-- once per change on page publish and served from memory by /a/<pub>/<edition> (pipeline/abm-lp/proof.ts).
create table if not exists abm_lp_ebooks (
  company_id text not null,
  id text not null,
  doc jsonb not null,
  updated_at timestamptz not null default now(),
  primary key (company_id, id)
);
-- The ebook editor's conflict check (rev): a save names the version it was based on; a newer one → 409 stale.
alter table abm_lp_ebooks add column if not exists version int not null default 1;
create table if not exists abm_lp_ebook_snaps (
  pub text primary key,                             -- the public id in reader links
  company_id text not null,
  ebook_id text not null,
  stamp text not null,
  doc jsonb not null,
  updated_at timestamptz not null default now(),
  unique (company_id, ebook_id)
);
-- Make version / chat changes with the AI writer (pipeline/abm-lp/make.ts): steps for the editor's chat panel,
-- what changed, and the version as it was (undo).
create table if not exists abm_lp_jobs (
  id text primary key,
  company_id text not null,
  page_id text not null,
  version_id text not null,
  kind text not null,                               -- make | change
  instruction text,
  status text not null default 'running',           -- running | done | failed
  steps jsonb not null default '[]',
  message text,
  result jsonb,
  before jsonb,
  error text,
  code text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);
create index if not exists abm_lp_jobs_version on abm_lp_jobs (company_id, page_id, version_id, created_at desc);

-- One-time jobs, each run once.
create table if not exists ops_once (
  name text primary key,
  ran_at timestamptz not null default now(),
  note text not null default ''
);
-- The Company › Knowledge facts each draft used ("Used N facts" under it): ids only, from the writer's Used line.
alter table pr_requests add column if not exists facts jsonb;
alter table pr_pitches add column if not exists facts jsonb;
alter table abm_actions add column if not exists facts jsonb;
alter table abm_assets add column if not exists facts jsonb;
alter table abm_page_versions add column if not exists facts jsonb;
alter table outbound_emails add column if not exists facts jsonb;

-- ---- Tables once created by app code at first use (now here) --------------------------------
-- Your own media-generation keys (pipeline/ads/keys.ts), sealed.
create table if not exists gen_keys (company_id text primary key, doc text not null, updated_at timestamptz not null default now());
-- X bookmarks import: the sealed sign-in per workspace (pipeline/imports/x-bookmarks.ts).
create table if not exists x_import_tokens (
  workspace_id text primary key, sealed text not null, sync_daily boolean not null default true,
  last_sync timestamptz, imported int not null default 0, updated_at timestamptz not null default now());
