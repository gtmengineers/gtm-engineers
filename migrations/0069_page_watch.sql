-- 0061_page_watch.sql: a page that changes starts an agent (step 5; "yes push it, then
-- step 5"). A page trigger's page is checked every 6 hours: a free fetch first; the paid page reader (under $0.01 a
-- check) only when the customer switches it on for that page. The first look is kept as the baseline; after that a
-- change in the page's text (lines added or removed) becomes one 'page.changed' event.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
alter table agent_triggers drop constraint if exists agent_triggers_event_check;
alter table agent_triggers add constraint agent_triggers_event_check
  check (event in ('crm.deal.created', 'crm.deal.stage', 'crm.deal.won', 'crm.deal.lost', 'webhook', 'reply', 'page.changed'));

-- The last look at each page trigger's page.
create table if not exists page_watches (
  company_id uuid not null,
  trigger_id text not null,
  url text not null,
  reader text,                      -- 'free' or 'paid': which read the text came from (a switch starts a new baseline)
  title text,
  body text,                        -- the page's text, one line per block, at most 100 KB
  checked_at timestamptz,
  changed_at timestamptz,
  error text,                       -- why the last check couldn't read it, in words
  primary key (company_id, trigger_id),
  foreign key (company_id, trigger_id) references agent_triggers (company_id, id) on delete cascade
);
