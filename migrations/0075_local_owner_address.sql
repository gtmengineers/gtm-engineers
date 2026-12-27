-- 0067_local_owner_address.sql: the Mac/Windows app's own person is me@gtm-engineers.local (was an old project name).
-- An app installed before keeps its company: the person, the company's owner address and its member row move to the new
-- address, unless that address is already there. Servers have no such person, so nothing changes for them.
update users set email = 'me@gtm-engineers.local'
  where email = 'me@kalmantic.local' and not exists (select 1 from users where email = 'me@gtm-engineers.local');
update workspaces set owner_email = 'me@gtm-engineers.local' where owner_email = 'me@kalmantic.local';
update members m set email = 'me@gtm-engineers.local'
  where m.email = 'me@kalmantic.local'
    and not exists (select 1 from members x where x.workspace_id = m.workspace_id and x.email = 'me@gtm-engineers.local');
