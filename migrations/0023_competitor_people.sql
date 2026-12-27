-- 0023_competitor_people.sql: people at a competitor whose LinkedIn posts are followed (founders, CEO, heads of
-- marketing). [{ url, name, title, on, seen: [post urls], source: "site" | "search" | "you" }]. track_people is the
-- competitor's switch; each person has its own on.
alter table competitor_watch add column if not exists people jsonb;
alter table competitor_watch add column if not exists track_people boolean not null default false;
