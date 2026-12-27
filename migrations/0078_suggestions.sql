-- 0078_suggestions.sql: proactive suggestions.
-- While the app is open, each agent looks at the data already stored (no new paid calls, no AI) and posts a card
-- when it sees something worth doing: a rank that fell, a reply waiting, an account on the pricing page. Chief of
-- staff posts only when two or more agents saw the same thing (the same account, competitor …); their own cards
-- are then folded into Chief's, so nothing shows twice. A card that costs money says its price and runs only after
-- a yes. Every card says why, and can be hidden or undone.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.
create table if not exists suggestions (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  agent text not null,                              -- search | abm | outbound | linkedin | pr | ads | newsletter | creatives | chief
  kind text not null,                               -- e.g. search.rankDrop, abm.pricingVisits, chief.together
  subject_key text not null,                        -- what it is about: account:brightline.com, query:clause library software …
  title text not null,
  why text not null,                                -- the evidence, with numbers and dates
  source text not null default '',                  -- the short line under the agent's name: "from site visits"
  action jsonb not null,                            -- { label, open: { agent, panel, params } } or { label, run: { action, args } | { job, input } }
  paid jsonb,                                       -- { cents, label } when the action costs money (runs only after a yes)
  urgent boolean not null default false,
  status text not null default 'open' check (status in ('open', 'done', 'hidden', 'folded', 'expired')),
  folded_into uuid references suggestions on delete set null,  -- Chief's card this one is shown inside
  evidence jsonb not null default '[]'::jsonb,      -- [{ agent, text, at }]
  day date not null,                                -- the company's day it was made on (one card per thing a day)
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  acted_at timestamptz,
  acted_by text,
  hidden_until timestamptz,
  unique (company_id, kind, subject_key, day)
);
create index if not exists suggestions_open on suggestions (company_id, status, created_at desc);
create index if not exists suggestions_subject on suggestions (company_id, kind, subject_key, created_at desc);

-- Per company: kinds the team turned off, quiet hours (no nudges), and when the agents last looked.
create table if not exists suggestion_prefs (
  company_id uuid primary key references workspaces on delete cascade,
  muted text[] not null default '{}',
  quiet_from smallint check (quiet_from between 0 and 23),   -- local hour, the company's time zone
  quiet_to smallint check (quiet_to between 0 and 23),
  checked_at timestamptz,
  updated_at timestamptz not null default now()
);
