-- 0125_replaced_links.sql: a job that replaces another in the work graph.
-- A Continue carries on a stopped answer, and Work's Try again reruns a failed job. Both now hang under the job they
-- replace with a `replaced` link (parent = the old job, child = the new one). Completion reads it: a job that has been
-- replaced no longer holds or fails its step; its replacement does. Before, completion told a step's answers from its
-- work by the `plan:` key or `input.attempt`, so a Continue of a delegated answer (a `task:` key) left the stopped
-- answer failing the step, and a Try again ran outside the plan altogether.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table job_links drop constraint if exists job_links_kind_check;
alter table job_links add constraint job_links_kind_check check (kind in ('approved', 'started', 'handed', 'replaced'));

-- Continues made before this file: each replaces the answer it carried on from (`input.continueFrom`).
insert into job_links (parent_job, child_job, kind)
  select (j.input->>'continueFrom')::uuid, j.id, 'replaced' from jobs j
   where j.input->>'continueFrom' ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$'
     and (j.input->>'continueFrom')::uuid <> j.id
     and exists (select 1 from jobs p where p.id = (j.input->>'continueFrom')::uuid)
  on conflict do nothing;
