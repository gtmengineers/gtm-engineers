-- 0038_abm_on_by_default.sql: new companies start with ABM unlocked (a new customer had to "Request access").
-- Existing companies keep what they have.
alter table workspaces alter column agents set default array['search','social','newsletter','outbound','creatives','abm'];
