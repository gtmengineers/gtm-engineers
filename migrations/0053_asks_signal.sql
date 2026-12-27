-- 0045_asks_signal.sql: a person's asks in the chat are jobs (kind chief.ask): on the server's company AI, or on their
-- own Claude Code in the Mac app (a "desktop" ask: it pauses if the app closes and resumes when it opens). Their answers
-- reach the open chat through the live channel: job writes now also signal chief.asks.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix forward
-- with a new file.
create or replace function pipeline.jobs_changed() returns trigger language plpgsql as $$
declare r record;
begin
  for r in select distinct company_id from (select company_id from new_rows) x loop
    perform pipeline.notify_views(r.company_id, array['frame.activity', 'frame.work', 'frame.agents', 'chief.asks']);
  end loop;
  return null;
end $$;
create index if not exists jobs_asks on jobs (company_id, created_by, created_at desc) where kind = 'chief.ask';
