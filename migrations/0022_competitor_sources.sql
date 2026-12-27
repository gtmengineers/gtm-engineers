-- 0022_competitor_sources.sql: which page or account each kind reads for a competitor, when the person set it
-- ("Not this one? Paste the right link"). { linkedin: { url, name }, google: { id, name, url }, meta: { id, name, url } }.
-- What the first look matched (name, id, link, picture) stays in ads_found; this overrides it.
alter table competitor_watch add column if not exists sources jsonb;
