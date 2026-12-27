-- 0012_skills.sql: a company's own skills. Our built-in skills ship with the app (plugin/); a team
-- adds its own (a SKILL.md, the format Claude Code uses) so every teammate and every AI app signed in to the company
-- gets them. Each save is a new version; the newest is used.
create table if not exists skills (
  id uuid primary key default gen_random_uuid(),
  company_id uuid not null,
  slug text not null,
  title text not null,
  description text not null,
  version int not null default 1,
  updated_by text,
  updated_at timestamptz not null default now(),
  archived_at timestamptz,
  unique (company_id, slug)
);
create table if not exists skill_versions (
  skill_id uuid not null references skills on delete cascade,
  version int not null,
  body text not null,
  saved_by text,
  saved_at timestamptz not null default now(),
  primary key (skill_id, version)
);
