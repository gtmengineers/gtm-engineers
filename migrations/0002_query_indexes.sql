-- migrate: no-transaction
-- 0002_query_indexes.sql: indexes for the query shapes that would read a whole big table once a customer is
-- large, found by pipeline/ops/query-plans.ts (test-suite query shapes planned against big-customer volume). Built
-- concurrently so live keeps reading and writing while they build.

-- Outbound cells by column: a column's values, fill counts, matches, dedupe, and the cascade when a column is deleted.
create index concurrently if not exists cells_column_idx on cells (column_id);

-- A table's runs, newest first (run history, "is anything running", the progress bar).
create index concurrently if not exists runs_table_idx on runs (table_id, created_at desc);

-- Sends: by email (every reply/bounce/open event looks its send up; "already emailed" checks), by table (newest
-- first), by workspace + email, by plan.
create index concurrently if not exists sends_email_idx on sends (lower(email));
create index concurrently if not exists sends_table_idx on sends (table_id, created_at desc);
create index concurrently if not exists sends_ws_email_idx on sends (workspace_id, lower(email));
create index concurrently if not exists sends_plan_idx on sends (plan_id) where plan_id is not null;

-- Cost ledger by action (already charged for this today? last run of a scheduled job).
create index concurrently if not exists ledger_action_idx on ledger (action_key, at desc);

-- What a table run cost so far (run history): provider calls by run.
create index concurrently if not exists provider_calls_run_idx on provider_calls (run_id) where run_id is not null;

-- A play run from its table.
create index concurrently if not exists play_runs_table_idx on play_runs (table_id) where table_id is not null;
