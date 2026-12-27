-- One random id per install, for anonymous usage counts (crates/telemetry). Not tied to any person, company or email.
create table if not exists install (
  only_one boolean primary key default true check (only_one),
  id uuid not null default gen_random_uuid(),
  created_at timestamptz not null default now()
);
