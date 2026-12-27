-- 0081_company_write_in.sql: "Write in", the language the agents write the company's content in (emails, posts,
-- pages, ads, briefs), per company and separate from each person's app language.
-- Null = the company's market language (English when the market isn't known). Same twelve codes as users.lang.
-- Runs once, in its own transaction, on the next release. Never edit it after it has been applied anywhere: fix
-- forward with a new file.
alter table workspaces add column if not exists write_in text
  check (write_in is null or write_in in ('en','de','fr','es','it','nl','pt','sv','da','no','fi','ja'));
