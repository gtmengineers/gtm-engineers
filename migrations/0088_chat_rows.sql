-- 0088_chat_rows.sql: agent chats as rows instead of one transcript blob. `chat` is a header row per chat
-- (title, archived, version, the Claude Code / Codex session it last ran in); `chat_message` holds one row per message, appended only: a send never rewrites the
-- transcript, so two windows can't drop each other's lines. seq is unique per chat and handed out under the chat row's
-- lock; client_key (the screen's one-time id for a send) is unique per chat, so a double click gets the first message
-- back. `chat_summary` keeps dated summaries of long chats, each built from the original messages of one recorded range
-- (never from an older summary). memory_notes gain a pinned core, replaced-by history (a correction keeps the old note)
-- and full-text search. Runs once, in its own transaction, on the next release. Never edit it after it has been
-- applied anywhere: fix forward with a new file.

create table if not exists chat (
  company_id uuid not null references workspaces on delete cascade,
  id text not null,                                   -- the chat's id from the screen
  user_id uuid references users on delete cascade,
  agent text not null,
  title text,
  version bigint not null default 0,                  -- goes up on every new message, rename or archive
  next_seq int not null default 1,                    -- the next message's seq
  summary text,                                       -- 2–3 lines of the whole chat, for later chats
  noted_seq int not null default 0,                   -- messages up to here already read for notes and the summary
  tried_at timestamptz,                               -- last failed memory pass (no AI yet): try again later
  cli text,                                           -- the CLI the chat last ran in (claude | codex)
  cli_session_id text,                                -- its session, to resume; a cache: these rows stay the record
  archived_at timestamptz,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  primary key (company_id, id)
);
create index if not exists chat_list on chat (company_id, user_id, agent, updated_at desc);

create table if not exists chat_message (
  company_id uuid not null,
  chat_id text not null,
  seq int not null,
  role text not null check (role in ('user', 'assistant', 'tool')),
  text text not null,
  job_id text,                                        -- a question's chief.ask job; an answer's job too
  client_key text,
  created_at timestamptz not null default now(),
  tsv tsvector generated always as (to_tsvector('english'::regconfig, text)) stored,
  primary key (company_id, chat_id, seq),
  unique (company_id, chat_id, client_key),
  foreign key (company_id, chat_id) references chat (company_id, id) on delete cascade
);
create index if not exists chat_message_job on chat_message (company_id, job_id) where job_id is not null;
create index if not exists chat_message_tsv on chat_message using gin (tsv);

create table if not exists chat_summary (
  company_id uuid not null,
  chat_id text not null,
  from_seq int not null,
  to_seq int not null,
  from_at timestamptz,
  to_at timestamptz,
  text text not null,
  created_at timestamptz not null default now(),
  primary key (company_id, chat_id, from_seq),
  check (to_seq >= from_seq),
  foreign key (company_id, chat_id) references chat (company_id, id) on delete cascade
);

alter table memory_notes add column if not exists pinned boolean not null default false;
alter table memory_notes add column if not exists replaced_by uuid references memory_notes on delete set null;
alter table memory_notes add column if not exists replaced_at timestamptz;
alter table memory_notes add column if not exists tsv tsvector generated always as (to_tsvector('english'::regconfig, text)) stored;
create index if not exists memory_notes_tsv on memory_notes using gin (tsv);
