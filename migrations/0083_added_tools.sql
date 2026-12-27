-- 0085_added_tools.sql: tools a company adds itself ("If I want to connect any random MCP to the app,
-- how can I do this?"). Settings › Connections › Add a tool: a remote MCP server by URL, or a local command (Mac app
-- only). Its key or headers are kept sealed in client_secrets (name 'mcp:<id>'), never here. The tool list is cached
-- with each tool's read/change label; people can flip a label. Agents use read tools freely; a change asks first in
-- chat. Every call is logged in added_tool_calls.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.
create table if not exists added_tools (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  name text not null,
  transport text not null check (transport in ('http', 'stdio')),
  url text,                                          -- http: the server's address (no key in it)
  command text,                                      -- stdio: the program to start (Mac app only)
  args jsonb not null default '[]'::jsonb,           -- stdio: its arguments
  preset text,                                       -- e.g. 'instantly' when added with one click
  agents text[] not null default '{}',               -- which agents may use it
  tools jsonb not null default '[]'::jsonb,          -- [{ name, title, description, schema, kind: read|change, auto, flipped }]
  status text not null default 'new' check (status in ('new', 'ok', 'failed')),
  last_error text,
  checked_at timestamptz,
  created_by uuid,
  created_at timestamptz not null default now(),
  unique (company_id, name)
);
create index if not exists added_tools_company on added_tools (company_id);

create table if not exists added_tool_calls (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null references workspaces on delete cascade,
  tool_id uuid references added_tools on delete set null,
  server_name text not null,
  tool text not null,
  agent text not null,
  kind text not null check (kind in ('read', 'change')),
  args jsonb not null default '{}'::jsonb,
  state text not null check (state in ('asked', 'running', 'done', 'failed', 'declined')),
  result text,                                       -- the first part of what came back, shown in the chat
  error text,
  ask_id text,                                       -- the chat ask (chief.ask job) or team chat message it came from
  chat_id text,
  asked_by uuid,
  decided_by uuid,
  created_at timestamptz not null default now(),
  done_at timestamptz
);
create index if not exists added_tool_calls_company on added_tool_calls (company_id, created_at desc);
