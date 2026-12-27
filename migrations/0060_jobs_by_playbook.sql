-- migrate: no-transaction
-- 0052_jobs_by_playbook.sql: a playbook's Activity (what its runs did) reads its jobs by the playbook id in the job's
-- input. One index so that read stays one index scan per company, however many jobs it has.
-- Never edit it after it has been applied anywhere: fix forward with a new file.
create index concurrently if not exists jobs_by_input_id on jobs (company_id, (input->>'id'), created_at desc) where input ? 'id';
