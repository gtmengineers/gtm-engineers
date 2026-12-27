-- 0086_chat_memory.sql: agent chats remember. Each chat keeps its whole transcript (chat_memory.turns), a rolling
-- summary of the older part of a very long chat, and a short summary for later chats. memory_notes holds what the
-- agents were told to keep (facts, decisions, preferences, corrections), per company, or per person when personal.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

create table if not exists chat_memory (
  company_id uuid not null references workspaces on delete cascade,
  chat_id text not null,                              -- the chat's id from the screen
  user_id uuid references users on delete cascade,
  agent text not null,
  turns jsonb not null default '[]'::jsonb,           -- [{ role: user|assistant, text, job? }], oldest first, all of them
  older text,                                         -- rolling summary of turns[0 .. older_turns) for long chats
  older_turns int not null default 0,
  summary text,                                       -- 2–3 lines of the whole chat, for later chats
  noted_turns int not null default 0,                 -- turns already read for notes and the summary
  folded_len int not null default 0,                  -- transcript size when the rolling summary was last looked at
  last_at timestamptz not null default now(),         -- last question or answer
  tried_at timestamptz,                               -- last failed memory pass (no AI yet): try again later
  created_at timestamptz not null default now(),
  primary key (company_id, chat_id)
);
create index if not exists chat_memory_recent on chat_memory (company_id, user_id, last_at desc);

create table if not exists memory_notes (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  user_id uuid references users on delete cascade,    -- null: the whole company; set: this person's own
  text text not null,
  kind text not null default 'fact' check (kind in ('fact', 'decision', 'preference', 'correction')),
  agent text,                                         -- null: every agent
  source_chat text,
  source_agent text,
  source_at timestamptz not null default now(),
  created_by uuid references users on delete set null,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  forgotten_at timestamptz
);
create index if not exists memory_notes_live on memory_notes (company_id, updated_at desc) where forgotten_at is null;
