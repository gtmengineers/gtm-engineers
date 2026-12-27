-- Run once by contracts/oss-build.sh after the migrations when FAKE_SERVICES=1 (fresh database every build).
-- 1. The local workspace with a fixed id (Node's and Rust's local mode both take the first workspace), so webhook
--    bodies that name the company (Nango's organization_id) and their HMAC signatures are the same on every run.
-- 2. The DNS / site checks that make a hosted-pages address active can't be faked through the app: they ask public
--    DNS or fetch https://<their site>/... Stand in for "the check passed": a path site, already active, on a
--    reserved .example host. Nothing re-checks it unless someone posts to /api/abm/lp/domain.
set search_path to pipeline, public;
insert into workspaces (id, name) values ('c0de0000-0000-4000-8000-00000000fa4e', 'My company') on conflict do nothing;
insert into abm_lp_domains (company_id, host, path, status, cert, checked_at)
  values ('c0de0000-0000-4000-8000-00000000fa4e', 'www.contract-test.example', '/resources', 'active', 'issued', now())
  on conflict do nothing;
