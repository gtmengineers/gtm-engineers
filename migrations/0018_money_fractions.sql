-- 0018_money_fractions.sql: runs are charged their exact cost now (fractions of a cent), so the two
-- amount columns that were whole numbers take fractions too. Saving 12.15 into them failed.
alter table outbound_more alter column credits type numeric using credits::numeric;
alter table wh.tool_runs alter column credits type numeric using credits::numeric;
