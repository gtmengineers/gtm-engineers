-- 0050_playbooks.sql: playbooks written in plain English. The customer's words, the steps they became
-- (each tagged can do / partly / not possible, checked against lib/playbooks.ts), on or off, the last test and run.
-- A playbook that's on has a schedule (agent_schedules id 'playbook:<id>', job playbook.run).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file. Tables live in the pipeline schema (search_path is set to pipeline, public, extensions).
create table if not exists playbooks (
  company_id uuid not null references workspaces on delete cascade,
  id text not null,
  name text not null,
  prompt text not null,
  steps jsonb not null default '[]',
  url text,
  state text not null default 'draft' check (state in ('draft', 'on', 'off')),
  tested jsonb,
  last_run text,
  created_by uuid,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now(),
  primary key (company_id, id)
);
-- Open Playbooks views follow every change (the live channel), like Work.
create or replace function playbooks_changed() returns trigger language plpgsql as $$
begin
  perform pipeline.notify_views(coalesce(new.company_id, old.company_id), array['chief.playbooks']);
  return null;
end $$;
drop trigger if exists playbooks_changed on playbooks;
create trigger playbooks_changed after insert or update or delete on playbooks for each row execute function playbooks_changed();
