-- 0085_suggest_lanes.sql: proactive suggestions that keep reading all day but speak rarely.
-- Each card a watcher makes becomes, at most once, a message from its agent in one of three lanes (now / next /
-- digest), after noise rules, quiet hours, weekends, daily caps and a 7-day cool-down. A pass with nothing to say
-- leaves one line in the activity list. "Not now / Already done / Not useful / Wrong" each change something the
-- person can see; per-kind scores move a kind that keeps being dismissed to the digest. Everything stays in our tables.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

-- Global controls: weekends off, urgent can break through quiet hours, paused until, known-change windows
-- ([{ from, to, label }], dates), which AI writes, per-watcher settings ({ kind: { on, lane, threshold } }), and the
-- AI step's back-off. quiet_default: no quiet hours were picked, so 19:00–08:00 applies.
alter table suggestion_prefs add column if not exists weekends_off boolean not null default true;
alter table suggestion_prefs add column if not exists urgent_breaks boolean not null default false;
alter table suggestion_prefs add column if not exists paused_until timestamptz;
alter table suggestion_prefs add column if not exists known_changes jsonb not null default '[]'::jsonb;
alter table suggestion_prefs add column if not exists writer text not null default 'auto'
  check (writer in ('auto', 'claude', 'codex'));
alter table suggestion_prefs add column if not exists quiet_default boolean not null default true;
alter table suggestion_prefs add column if not exists watchers jsonb not null default '{}'::jsonb;
alter table suggestion_prefs add column if not exists ai_wait_until timestamptz;
alter table suggestion_prefs add column if not exists ai_wait_min int not null default 0;
alter table suggestion_prefs add column if not exists swept_on date;       -- the daily stale-work sweep
alter table suggestion_prefs add column if not exists weekly_on date;      -- the Monday slow-trend roll-up

-- A sync run that loads history (first load, re-sync, backfill): metric watchers stay silent on that source a day.
alter table wh.sync_runs add column if not exists full_load boolean not null default false;

-- The agents' messages for the chats. held = waiting for the next digest (not shown on its own); a roll-up (digest,
-- "while you were away", brief) lists what it holds in ids, and those rows point back through rolled_into.
create table if not exists suggest_inbox (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  suggestion_id uuid references suggestions on delete set null,
  agent text not null,
  kind text not null,
  subject_key text not null default '',
  lane text not null check (lane in ('now', 'next', 'digest')),
  at timestamptz not null,
  texts jsonb not null,                             -- { text: msg, why: msg } (messages, rendered per reader)
  words jsonb,                                      -- the AI's checked words { headline, why, next }, English
  words_by text,                                    -- Claude | ChatGPT
  button jsonb,                                     -- { label: msg, action, args }
  story jsonb,                                      -- { account, sources: [] }
  notify boolean not null default false,
  held boolean not null default false,
  rolled_into uuid,
  ids uuid[] not null default '{}',
  away_since timestamptz,
  delivered_at timestamptz,
  notified_at timestamptz,
  created_at timestamptz not null default now()
);
create index if not exists suggest_inbox_at on suggest_inbox (company_id, at desc);
create index if not exists suggest_inbox_held on suggest_inbox (company_id, held) where held and rolled_into is null;

-- What was said, per thing, for 30 days: the cool-down ("once a week unless it doubles") and "since last time".
create table if not exists suggest_said (
  company_id uuid not null references workspaces on delete cascade,
  kind text not null,
  subject_key text not null,
  said_at timestamptz not null,
  direction text not null default '',
  size double precision not null default 0,
  fingerprint text not null default '',
  primary key (company_id, kind, subject_key, said_at)
);

-- "Not useful" and "Wrong": this kind for this thing stays quiet until `until`; Wrong keeps the evidence for review.
create table if not exists suggest_mutes (
  company_id uuid not null references workspaces on delete cascade,
  kind text not null,
  subject_key text not null,
  until timestamptz not null,
  reason text not null,
  note text,
  evidence jsonb,
  at timestamptz not null default now(),
  primary key (company_id, kind, subject_key)
);

-- The local measuring log: every candidate, whether it was shown, its lane, and what came of it.
create table if not exists suggest_log (
  id bigserial primary key,
  company_id uuid not null references workspaces on delete cascade,
  at timestamptz not null,
  kind text not null,
  subject_key text not null default '',
  suggestion_id uuid,
  inbox_id uuid,
  lane text,
  shown boolean not null default false,
  held_back boolean not null default false,        -- passed the gates, stayed under a cap
  why text,                                         -- why it wasn't shown (cooldown, muted, quiet, cap, off …)
  outcome text check (outcome is null or outcome in ('acted', 'dismissed', 'ignored', 'expired')),
  reason text,                                      -- dismissed: not_now | not_useful | wrong
  outcome_at timestamptz
);
create index if not exists suggest_log_kind on suggest_log (company_id, kind, at desc);
create index if not exists suggest_log_suggestion on suggest_log (company_id, suggestion_id);

-- Per kind: acted and dismissed counts (a Beta's two sides), and a move to digest-only after 3 dismissals in 14 days.
create table if not exists suggest_scores (
  company_id uuid not null references workspaces on delete cascade,
  kind text not null,
  acted double precision not null default 0,
  dismissed double precision not null default 0,
  demoted_at timestamptz,
  undone_at timestamptz,
  primary key (company_id, kind)
);

-- A watcher that keeps failing pauses (5 in a row, 1 for an expired sign-in) and says so once.
create table if not exists suggest_watchers (
  company_id uuid not null references workspaces on delete cascade,
  watcher text not null,
  fails int not null default 0,
  paused_at timestamptz,
  said boolean not null default false,
  last_error text,
  updated_at timestamptz not null default now(),
  primary key (company_id, watcher)
);

-- The AI's words, kept by a fingerprint of the evidence: the same change is never explained twice.
create table if not exists suggest_words (
  company_id uuid not null references workspaces on delete cascade,
  fingerprint text not null,
  words jsonb not null,
  words_by text,
  at timestamptz not null default now(),
  primary key (company_id, fingerprint)
);

-- What the agents checked, one line each ("Checked 4 sources at 2:10. Nothing unusual.").
create table if not exists suggest_activity (
  id bigserial primary key,
  company_id uuid not null references workspaces on delete cascade,
  at timestamptz not null,
  texts jsonb not null,
  nothing boolean not null default false
);
create index if not exists suggest_activity_at on suggest_activity (company_id, at desc);
