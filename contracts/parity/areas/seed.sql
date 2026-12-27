-- The area builders' check: "Act A"/"Act B" (demo records in every area, saved table edits), "Act A own"/"Act B own"
-- (a company with its own ABM document) and "Act A new"/"Act B new" (nothing at all: own ABM with an empty document,
-- the new-company profiles elsewhere). The records themselves come from seed-records.sql (check.mjs `before`).
create or replace function pg_temp.seed_areas(nm text) returns void language plpgsql as $$
declare c uuid; own uuid; nw uuid; o uuid := (select id from users where email = 'owner@example.com');
        e uuid; v uuid;
begin
  delete from workspaces where name in (nm, nm || ' own', nm || ' new');
  insert into workspaces (name, domain) values (nm, 'act.example') returning id into c;
  insert into workspaces (name, domain) values (nm || ' own', 'own.example') returning id into own;
  insert into workspaces (name, domain) values (nm || ' new', 'new.example') returning id into nw;
  insert into users (email, name) values ('editor-areas@example.com', 'Eddie Editor') on conflict (email) do update set name = excluded.name returning id into e;
  insert into users (email, name) values ('viewer-areas@example.com', 'Vic Viewer') on conflict (email) do update set name = excluded.name returning id into v;
  insert into memberships (user_id, scope, scope_id, role) values
    (o, 'company', c, 'owner'), (e, 'company', c, 'editor'), (v, 'company', c, 'viewer'),
    (o, 'company', own, 'owner'), (e, 'company', own, 'editor'), (v, 'company', own, 'viewer'),
    (o, 'company', nw, 'owner');
  -- Saved table edits (table.save): an edited row, a new row, a removed row, Keep/Skip and the columns.
  insert into wh.records (company_id, area, kind, key, doc, sort) values
    (c, 'outbound', 'table:outbound.list', '=', '{"value":{"rows":{"r1":{"id":"r1","cells":{"company":"Edited Co","person":"Ed It"}},"n1":{"id":"n1","cells":{"company":"Added Co"}}},"removed":["r2"],"kept":{"r3":"Keep","r4":"Skip"},"cols":[{"id":"company","label":"Company","kind":"text","width":200}]}}', 0),
    (c, 'pr', 'table:pr.legalPress', '=', '{"value":{"rows":{},"removed":["r1"],"kept":{}}}', 0),
    (own, 'abm', 'table:abm.list.accounts', '=', '{"value":{"rows":{},"removed":["r1"],"kept":{}}}', 0);
  insert into abm_flow (company_id, doc, version) values (own::text, $j${
    "accounts": [
      {"id": "acme", "name": "Acme Freight", "domain": "acme.example", "icps": ["Legal ops"], "priority": "1:1", "owner": "Rita", "stage": "sales",
       "employees": 1250, "place": "Austin, TX", "deal": true, "picked": {"why": "Raised Series C"}, "latest": "Visited pricing",
       "ads": {"impressions": 4200, "clicks": 31, "spend": 212.5},
       "handoff": {"to": "Rita"}, "peopleAsked": true,
       "people": [
         {"id": "p1", "name": "Ann Lee", "title": "CFO", "role": "Economic buyer", "engagement": "engaged", "latest": "Opened pricing · 2 d", "source": "HubSpot", "email": "ann@acme.example", "emailOk": true},
         {"id": "p2", "name": "Bo Chen", "title": "Head of IT", "role": "Technical", "engagement": "reached", "source": "Found", "email": "bo@acme.example", "emailOk": false},
         {"id": "p3", "name": "Cy Dunn", "title": "Analyst", "engagement": "none", "source": "Found"}
       ],
       "signals": [
         {"id": "s1", "kind": "pricing", "what": "Visited pricing", "who": "Ann Lee", "role": "Economic buyer", "personId": "p1", "at": "2026-12-19T10:00:00.000Z", "source": "Website tag"},
         {"id": "s2", "kind": "demo", "what": "Asked for a demo", "who": "Ann Lee", "role": "Economic buyer", "at": "2026-12-20T09:00:00.000Z", "source": "HubSpot"},
         {"id": "s3", "kind": "content", "tag": "engaged_post", "what": "Liked a post", "role": "none", "at": "2026-12-02T09:00:00.000Z", "eventAt": "2026-12-01T09:00:00.000Z", "source": "LinkedIn"},
         {"id": "s4", "kind": "ad", "what": "Clicked an ad", "role": "anonymous", "match": 0.5, "at": "2026-11-01T09:00:00.000Z", "source": "LinkedIn"},
         {"id": "s5", "kind": "other", "what": "Blog visit", "at": "2026-12-18T09:00:00.000Z", "source": "Website tag", "ignored": {"by": "Rita", "why": "staff"}},
         {"id": "s6", "kind": "mystery", "what": "Odd one", "at": "2026-12-21T01:00:00.000Z", "source": "Other"}
       ],
       "history": [
         {"to": "target", "at": "2026-10-01T09:00:00.000Z", "by": "Rita", "why": "Picked"},
         {"to": "aware", "at": "2026-11-02T09:00:00.000Z", "by": "Engine", "why": "Ad click"},
         {"to": "interested", "at": "2026-12-03T09:00:00.000Z", "by": "HubSpot sync", "why": "Form"},
         {"to": "sales", "at": "2026-12-20T09:00:00.000Z", "by": "Rita", "why": "Demo asked"}
       ]},
      {"id": "bolt", "name": "Bolt Logistics", "domain": "bolt.example", "priority": "1:few", "stage": "aware",
       "people": [{"id": "p4", "name": "Di Fox", "title": "Counsel", "role": "Champion", "engagement": "engaged", "source": "Found", "email": "di@bolt.example"}],
       "signals": [{"id": "s7", "kind": "hiring", "what": "Hiring a Contracts Manager", "at": "2026-12-15T09:00:00.000Z", "source": "Jobs"}],
       "history": [{"to": "target", "at": "2026-09-01T09:00:00.000Z", "by": "Rita"}, {"to": "aware", "at": "2026-10-01T09:00:00.000Z", "by": "playbook"}],
       "checkAsked": true},
      {"id": "cove", "name": "Cove Health", "domain": "cove.example", "icps": [], "stage": "opportunity", "people": [], "signals": [],
       "history": [{"to": "target", "at": "2026-12-10T09:00:00.000Z", "by": "Rita"}], "ads": {"impressions": 400, "clicks": 2, "spend": 9}}
    ],
    "plays": [
      {"id": "warm", "name": "Warm the aware", "stage": "aware", "cells": {"bolt": {}, "gone": {}}, "steps": [{"name": "Ads"}, {"name": "Email"}]},
      {"id": "close", "name": "Help sales close", "stage": "sales"}
    ],
    "campaigns": [
      {"id": "cm1", "name": "Tier 1 ads", "status": "live", "daily": 20, "spend": 140.25},
      {"id": "cm2", "name": "Draft ads", "status": "draft", "daily": 10, "spend": 0},
      {"id": "cm3", "name": "Ready ads", "status": "ready", "daily": 5, "spend": 200}
    ],
    "creatives": [
      {"id": "cr1", "name": "Acme ad", "headline": "Close faster", "intro": "Hi Acme", "img": "https://img.example/1.png", "accountId": "acme", "status": "waiting"},
      {"id": "cr2", "name": "General ad", "headline": "Contracts", "sub": "For legal teams", "status": "live"}
    ],
    "candidates": [
      {"id": "k1", "name": "Delta Rail", "domain": "delta.example", "icps": ["Legal ops"], "why": "Fits size", "fits": true},
      {"id": "k2", "name": "Echo Bio", "domain": "echo.example", "why": "Biotech", "fits": false, "whyNot": "Wrong industry", "decision": "dropped"},
      {"id": "k3", "name": "Fox Ports", "domain": "fox.example", "why": "Ports", "fits": false, "decision": "kept"}
    ],
    "finds": [{"domain": "delta.example", "fit": 82}],
    "asks": [{"id": "q1", "status": "waiting"}, {"id": "q2", "status": "writing"}, {"id": "q3", "status": "done"}],
    "sync": {"fitsAsked": true},
    "setup": {"done": true, "connected": {"hubspot": true, "slack": false, "tag": true, "linkedin": false}},
    "plan": {"signed": {}}
  }$j$::jsonb, 5);
end $$;
-- Other groups' checks seed competitors on "Act A"/"Act B": their summary would be refreshed as the company goes.
delete from wh.competitors where company_id in (select id from workspaces where name like 'Act _' or name like 'Act _ own' or name like 'Act _ new');
delete from abm_flow where company_id in (select id::text from workspaces where name like 'Act _ own' or name like 'Act _ new');
delete from wh.records where company_id in (select id from workspaces where name in ('Act A', 'Act B', 'Act A own', 'Act B own', 'Act A new', 'Act B new'));
select pg_temp.seed_areas('Act A');
select pg_temp.seed_areas('Act B');
