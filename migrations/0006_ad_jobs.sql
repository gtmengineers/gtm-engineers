-- 0006_ad_jobs.sql: Make an ad's jobs were kept only in the server's memory, so a release or restart
-- in the middle lost them and the screen waited forever. Each job's progress is now saved here; after a restart the
-- screen shows what finished, and a picture that was cut off says so.
create table if not exists ad_jobs (
  id text primary key,
  company_id text not null,
  kind text not null,               -- image | video
  size text not null,
  pay text not null,                -- credits | fal | higgsfield
  state text not null,              -- making | ready | failed
  versions jsonb not null,          -- [{ state, key?, video?, error? }]
  started_at timestamptz not null default now(),
  done_at timestamptz
);
create index if not exists ad_jobs_company on ad_jobs (company_id, started_at desc);
