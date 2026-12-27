-- 0105_work_graph.sql: one explicit work graph.
-- Before, which plan step a job worked for, which jobs a step waited for and what a plan spent were inferred from
-- scattered fields (input.after, input.askJob, input.attempt, client_key, approve.jobId, progress.started), each read
-- differently by completion, approvals and spend. Now:
--   * every job keeps the plan step it works for (plan_id, plan_round, plan_step, plan_attempt): set at its insert from
--     its own attempt (a step's answer, a Continue), or taken from the job that started it;
--   * job_links keeps who started whom, any number of parents per child: an approved yes (approved), an answer's tool
--     (started), a running job handing work on (handed: a brief's draft, a scheduled hand-off's answer). A shared job
--     (the same work already going) gains one more parent instead of losing the second;
--   * ledger.settled_at dates a settled charge by when it was settled (a hold made in December and settled in January
--     is January's).
-- Completion, approvals and spend all walk this one graph. Rows made before this file are filled in below, once.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table jobs add column if not exists plan_id uuid;
alter table jobs add column if not exists plan_round int;
alter table jobs add column if not exists plan_step int;
alter table jobs add column if not exists plan_attempt int;
create index if not exists jobs_plan_owner on jobs (plan_id, plan_round, plan_step, plan_attempt) where plan_id is not null;

create table if not exists job_links (
  parent_job uuid not null references jobs on delete cascade,
  child_job uuid not null references jobs on delete cascade,
  kind text not null check (kind in ('approved', 'started', 'handed')),
  created_at timestamptz not null default now(),
  primary key (parent_job, child_job),
  check (parent_job <> child_job)
);
create index if not exists job_links_child on job_links (child_job);

alter table ledger add column if not exists settled_at timestamptz;
update ledger set settled_at = at where status = 'settled' and settled_at is null;

-- `plan:<id>:r<round>:s<n>[:t<k>]` → {id, round, n, k}; anything else → null.
create or replace function job_plan_key(k text) returns text[] language sql immutable as $$
  select regexp_match(k, '^plan:([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}):r([0-9]+):s([0-9]+)(?::t([0-9]+))?$')
$$;

-- One more parent for a child; a child with no plan step takes its parent's.
create or replace function job_link(p uuid, c uuid, k text) returns void language plpgsql as $$
begin
  if p is null or c is null or p = c then
    return;
  end if;
  insert into job_links (parent_job, child_job, kind)
    select p, c, k where exists (select 1 from jobs where id = p) and exists (select 1 from jobs where id = c)
    on conflict do nothing;
  update jobs j set plan_id = o.plan_id, plan_round = o.plan_round, plan_step = o.plan_step, plan_attempt = o.plan_attempt
    from jobs o where j.id = c and o.id = p and j.plan_id is null and o.plan_id is not null;
end
$$;

-- A job's own plan step at its insert: its attempt (a step's answer, a Continue), its key, or the answer it continues.
create or replace function jobs_own() returns trigger language plpgsql as $$
declare
  m text[];
begin
  if new.plan_id is null then
    m := job_plan_key(coalesce(new.input->>'attempt', new.client_key));
    if m is not null then
      new.plan_id := m[1]::uuid;
      new.plan_round := m[2]::int;
      new.plan_step := m[3]::int;
      new.plan_attempt := coalesce(m[4]::int, 0);
    elsif new.input->>'continueOf' ~ '^[0-9a-f-]{36}$' then
      select plan_id, plan_round, plan_step, plan_attempt into new.plan_id, new.plan_round, new.plan_step, new.plan_attempt
        from jobs where id = (new.input->>'continueOf')::uuid;
    end if;
  end if;
  return new;
end
$$;
drop trigger if exists jobs_own on jobs;
create trigger jobs_own before insert on jobs for each row execute function jobs_own();

-- The links a job's input names (the approved yes it carries, the job it was handed on from) go into the graph at
-- insert, and when they are added later; the app adds the rest where the work is queued.
create or replace function jobs_link_named() returns trigger language plpgsql as $$
begin
  if new.input->>'askJob' ~ '^[0-9a-f-]{36}$'
     and (tg_op = 'INSERT' or (new.input->>'askJob') is distinct from (old.input->>'askJob')) then
    perform job_link((new.input->>'askJob')::uuid, new.id, 'approved');
  end if;
  if new.input->>'after' ~ '^[0-9a-f-]{36}$'
     and (tg_op = 'INSERT' or (new.input->>'after') is distinct from (old.input->>'after')) then
    perform job_link((new.input->>'after')::uuid, new.id, 'handed');
  end if;
  return null;
end
$$;
drop trigger if exists jobs_link_named on jobs;
create trigger jobs_link_named after insert or update of input on jobs for each row execute function jobs_link_named();

-- Rows from before this file, once: owners from keys and attempts (a Continue from its answer), links from every field
-- that named one, then each linked job takes its parent's plan step.
update jobs j set plan_id = m[1]::uuid, plan_round = m[2]::int, plan_step = m[3]::int, plan_attempt = coalesce(m[4]::int, 0)
  from (select id, job_plan_key(coalesce(input->>'attempt', client_key)) as m from jobs) x
 where j.id = x.id and x.m is not null and j.plan_id is null;
update jobs j set plan_id = o.plan_id, plan_round = o.plan_round, plan_step = o.plan_step, plan_attempt = o.plan_attempt
  from jobs o
 where j.plan_id is null and j.input->>'continueOf' ~ '^[0-9a-f-]{36}$' and o.id = (j.input->>'continueOf')::uuid and o.plan_id is not null;
insert into job_links (parent_job, child_job, kind)
  select (j.input->>'askJob')::uuid, j.id, 'approved' from jobs j
   where j.input->>'askJob' ~ '^[0-9a-f-]{36}$' and (j.input->>'askJob')::uuid <> j.id
     and exists (select 1 from jobs p where p.id = (j.input->>'askJob')::uuid)
  on conflict do nothing;
insert into job_links (parent_job, child_job, kind)
  select (j.input->>'after')::uuid, j.id, 'handed' from jobs j
   where j.input->>'after' ~ '^[0-9a-f-]{36}$' and (j.input->>'after')::uuid <> j.id
     and exists (select 1 from jobs p where p.id = (j.input->>'after')::uuid)
  on conflict do nothing;
insert into job_links (parent_job, child_job, kind)
  select a.id, (a.progress->'approve'->>'jobId')::uuid, 'approved' from jobs a
   where a.progress->'approve'->>'jobId' ~ '^[0-9a-f-]{36}$' and (a.progress->'approve'->>'jobId')::uuid <> a.id
     and exists (select 1 from jobs c where c.id = (a.progress->'approve'->>'jobId')::uuid)
  on conflict do nothing;
insert into job_links (parent_job, child_job, kind)
  select a.id, s.v::uuid, 'started' from jobs a, jsonb_array_elements_text(case when jsonb_typeof(a.progress->'started') = 'array' then a.progress->'started' else '[]'::jsonb end) s(v)
   where s.v ~ '^[0-9a-f-]{36}$' and s.v::uuid <> a.id and exists (select 1 from jobs c where c.id = s.v::uuid)
  on conflict do nothing;
with recursive down (id, plan_id, plan_round, plan_step, plan_attempt) as (
  select id, plan_id, plan_round, plan_step, plan_attempt from jobs where plan_id is not null
  union
  select l.child_job, d.plan_id, d.plan_round, d.plan_step, d.plan_attempt from job_links l join down d on l.parent_job = d.id
)
update jobs j set plan_id = x.plan_id, plan_round = x.plan_round, plan_step = x.plan_step, plan_attempt = x.plan_attempt
  from (select distinct on (id) * from down order by id, plan_id, plan_round, plan_step, plan_attempt) x
 where j.id = x.id and j.plan_id is null;
