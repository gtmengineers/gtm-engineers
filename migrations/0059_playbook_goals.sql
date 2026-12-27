-- 0051_playbook_goals.sql: goal playbooks. A playbook can chase a goal with a budget and a date
-- (followers, an ads budget, influencer prices): the goal, its plan (researching → ready → approved), its daily
-- readings and the last daily review live in one jsonb, shaped by lib/goals.ts. A goal playbook that's on has a
-- schedule (agent_schedules id 'playbook:<id>', job goal.review, daily 09:00).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table playbooks add column if not exists goal jsonb;
