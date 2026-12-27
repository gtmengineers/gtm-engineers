-- 0033_wh_keyword_judgment_wall.sql: wh.fct_keyword_judgment holds each company's own judgments,
-- but it was created after the wall was set up, so wh_reader (agents, Ask AI) could read every company's rows through the
-- schema-wide select grant. Same wall as the other company tables: row-level security, company_only for wh_reader.
-- Its company_id is text (as written by the keyword plan), so the policy compares text.
alter table wh.fct_keyword_judgment enable row level security;
do $$ begin
  if not exists (select 1 from pg_policies where schemaname = 'wh' and tablename = 'fct_keyword_judgment' and policyname = 'company_only') then
    create policy company_only on wh.fct_keyword_judgment for select to wh_reader using (company_id = nullif(current_setting('app.company_id', true), ''));
  end if;
exception when others then null; end $$;
