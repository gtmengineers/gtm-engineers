-- 0093_chat_tool_calls.sql: each tool call a chat run makes, kept with its result, so a retried run (the CLI broke
-- off after a tool had already done its work) gets the saved result back instead of doing the work twice.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.

create table if not exists chat_tool_calls (
  key text primary key,                                -- sha256 of (job, tool, arguments)
  company_id uuid not null references workspaces on delete cascade,
  job_id uuid not null references jobs on delete cascade,
  tool text not null,
  result jsonb not null,
  at timestamptz not null default now()
);
create index if not exists chat_tool_calls_job on chat_tool_calls (job_id);
