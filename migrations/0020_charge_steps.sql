-- 0020_charge_steps.sql: every provider a charge tried, in order: who, what for, what happened (answered,
-- refused, found nothing) and what it cost. History shows the chain; a backup that answered is never hidden.
alter table ledger add column if not exists steps jsonb;
