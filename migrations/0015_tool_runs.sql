-- 0015_tool_runs.sql: every More-tools run is kept: what was asked, what came back (the rows in the kind's
-- columns), when, and the table it went into. Recent runs reopen without paying again; the same question within 7 days
-- reuses the saved answer. In the warehouse so the customer's AI can read it (warehouse_query), behind the company wall.
create table if not exists wh.tool_runs (
  company_id uuid not null references pipeline.workspaces on delete cascade,
  id uuid not null default gen_random_uuid(),
  tool text not null,                      -- the tool's id, e.g. linkedin-user-posts
  name text not null,                      -- its name as people read it
  agent text not null,                     -- outbound | search | creatives | social | pr
  kind text not null,                      -- person | company | post | engager | ad | keyword | …
  input jsonb not null default '{}',
  input_key text not null,                 -- the input, normalised, for "asked the same within 7 days"
  rows jsonb not null default '[]',
  row_count int not null default 0,
  sample boolean not null default false,   -- made-up results (live data not connected)
  credits int not null default 0,
  table_id uuid,                           -- the Outbound table it opened as, when it did
  by_who text,
  created_at timestamptz not null default now(),
  primary key (company_id, id)
);
create index if not exists tool_runs_recent on wh.tool_runs (company_id, created_at desc);
create index if not exists tool_runs_same on wh.tool_runs (company_id, tool, input_key, created_at desc);

-- The company wall, as on every warehouse table: wh_reader sees only the company set for the session.
alter table wh.tool_runs enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh' and tablename = 'tool_runs' and policyname = 'company_only') then
    create policy company_only on wh.tool_runs for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), '')::uuid);
  end if;
  grant select on wh.tool_runs to wh_reader;
exception when others then null; end $$;
