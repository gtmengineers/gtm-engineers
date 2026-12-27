-- 0095_memory_generation.sql: "forget" reaches every Claude Code / Codex session that could have heard the fact
--. A company's memory has a generation that goes up, in the same transaction, with every
-- forget. A chat's saved CLI session carries the generation of the run that made it (read when that run's job was
-- queued, so a run that started before a forget counts as old); a session older than the company's generation is
-- never resumed, and Continue only carries on a stopped run's session made at the current generation. Standing notes
-- reach every chat without being said in it, so matching transcript text alone missed sessions that only heard the
-- fact through them.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

create table if not exists memory_generation (
  company_id uuid primary key references workspaces on delete cascade,
  gen bigint not null default 0,                       -- up by one with every forget
  bumped_at timestamptz not null default now()
);

-- The generation the chat's saved session was made at (0 for sessions kept before this file: the same as every
-- company's generation until its next forget).
alter table chat add column if not exists cli_session_gen bigint not null default 0;
