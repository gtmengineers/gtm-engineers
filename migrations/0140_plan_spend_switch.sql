-- 0140_plan_spend_switch.sql: "Spend up to $X a month without asking", per plan. Off by default. While it's
-- on, a paid card proposed inside the plan's work (paid data, pictures, videos, research; never anything that sends,
-- posts, publishes or changes something outside the app) is approved automatically when its price fits both $X and the
-- plan's monthly allowance (`work_graph::allow_in`). `auto_usd` null: $X is the plan's monthly limit. `auto_by`: who
-- switched it on (the yes is given as them).
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table goal_plans add column if not exists auto_spend boolean not null default false;
alter table goal_plans add column if not exists auto_usd numeric check (auto_usd is null or auto_usd >= 0);
alter table goal_plans add column if not exists auto_by uuid references users on delete set null;
alter table goal_plans add column if not exists auto_at timestamptz;
