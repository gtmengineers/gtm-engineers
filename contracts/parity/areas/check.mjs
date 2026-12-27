// The area builders (ABM, Outbound, LinkedIn, Newsletter, Creatives, PR, Ads): every view, list, item page and data
// tool the golden tests try (crates/areas/src/b/areas/golden), on a company with demo records in every area and saved
// table edits; `since` answers; who may run tools; then a company with its own ABM document and one with nothing.
//
// Known differences (intended: the app's bugs, not copied; the golden tests' `intended` has the same list). The check
// reports each of these presses as a difference; anything else it reports is a real one.
//   - abm.work?variant=toString, ads.report?range=toString, linkedin.post/toString: a built-in object name is an
//     unknown name in Rust (the app crashes on the first and answers NaN totals or an empty page for the others).
//   - outbound.tool.maps with fewer than three cities (and with a body that isn't JSON, so no cities): 400 "Name three
//     cities, separated by commas" (the app crashes into a 500).
//   - An item page for an item the company doesn't have, with nothing to fall back on: 404 "That … isn't in …" (the app
//     answers 500): abm.group/abm.play "nope" with own ABM, abm.group/abm.play, pr.journalist, ads.campaign and
//     outbound.campaign for the company with nothing.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

export const known = [
  "GET /api/v/abm.work?variant=toString", "GET /api/v/ads.report?range=toString", "GET /api/t/linkedin.post/toString",
  "outbound.tool.maps {cities: Boston}", "outbound.tool.maps \"not json\"",
  "GET /api/t/abm.group/nope (own)", "GET /api/t/abm.play/nope (own)",
  "GET /api/t/abm.group/acme (new)", "GET /api/t/abm.play/warm (new)", "GET /api/t/pr.journalist/j1 (new)",
  "GET /api/t/ads.campaign/c1 (new)", "GET /api/t/outbound.campaign/carriers-q1 (new)",
];

const here = dirname(fileURLToPath(import.meta.url));
const GOLDEN = join(here, "../../../crates/areas/src/b/areas/golden");
const AREAS = ["abm", "outbound", "linkedin", "newsletter", "creatives", "pr", "ads"];
const cases = AREAS.flatMap((a) => JSON.parse(readFileSync(join(GOLDEN, `${a}.json`), "utf8")).cases.map((x) => ({ ...x, area: a })));
const AREA_VERSION = 42;
const DOC_VERSION = 5;

export const people = { e: "editor-areas@example.com", v: "viewer-areas@example.com" };
export const kinds = ["none.%"];

export async function mask(id, sql) {
  const [w] = await sql(`select name from workspaces where id = $1`, [id]);
  const r = await sql(`select id::text as id, name from workspaces where name in ($1, $2)`, [`${w.name} own`, `${w.name} new`]);
  return { own: r.find((x) => x.name.endsWith(" own"))?.id, nw: r.find((x) => x.name.endsWith(" new"))?.id };
}
export async function before(c, sql) {
  const recs = readFileSync(join(here, "seed-records.sql"), "utf8");
  for (const co of [c.id, c.mask.own]) await sql(recs.replace("select c, x.*", `select '${co}'::uuid, x.*`));
  await sql(`update wh_mart.area_versions set version = ${AREA_VERSION}, updated_at = '2026-12-01T00:00:00Z' where company_id = any($1::uuid[])`, [[c.id, c.mask.own, c.mask.nw]]);
}
/** Lets the check ignore the time each answer was made (own ABM pages are made now). */
export const norm = (s) => s.replace(/"updatedAt":"[^"]*"/g, '"updatedAt":"<t>"');

const hash = (v) => [...JSON.stringify(v)].reduce((h, ch) => (h * 31 + ch.charCodeAt(0)) >>> 0, 7);
const qs = (o) => { const p = new URLSearchParams(); for (const [k, v] of Object.entries(o ?? {})) if (v !== undefined && v !== null) p.append(k, String(v)); const s = p.toString(); return s ? `?${s}` : ""; };
const get = (who, path) => [who, path, undefined, undefined, "GET"];
const view = (id, params = {}, who = "o") => get(who, `/api/v/${id}${qs(params)}`);
const thing = (kind, id, extra = "", who = "o") => get(who, `/api/t/${kind}/${encodeURIComponent(id)}${extra}`);
const list = (id, q = {}, who = "o") => get(who, `/api/l/${id}${qs({ ...(q.cursor != null ? { cursor: q.cursor } : {}), ...(q.filter ? { filter: q.filter } : {}), ...(q.sort ? { sort: q.sort } : {}), ...(q.params ?? {}) })}`);

/** Every case the golden tests try, as the screens ask for it. */
function everything() {
  const out = [];
  for (const x of cases) {
    if (x.kind === "views") out.push(view(x.id, x.arg ?? {}));
    else if (x.kind === "things") { if (x.arg) out.push(thing(x.id, x.arg)); }
    else if (x.kind === "lists") out.push(list(x.id, x.arg ?? {}));
    else out.push(["o", x.id, x.arg ?? {}]);
  }
  return out;
}
const firsts = (kind) => [...new Set(cases.filter((x) => x.kind === kind).map((x) => x.id))];

const OWN_VIEWS = ["abm.accounts", "abm.people", "abm.signals", "abm.stageChanges", "abm.work", "abm.needs", "abm.plays", "abm.buyingGroups", "abm.results", "abm.spend", "abm.candidates", "abm.ourAds", "abm.adsByAccount", "abm.connections"];

export const presses = (c) => [
  // A company with demo records everywhere.
  ...everything(),
  view("outbound.lists", { since: AREA_VERSION }), view("outbound.lists", { since: AREA_VERSION - 1 }), view("abm.home", { since: AREA_VERSION }),
  list("outbound.list", { params: { id: "legal-q1", since: AREA_VERSION } }), thing("pr.journalist", "j1", `?since=${AREA_VERSION}`),
  view("abm.accounts", { since: "4x2" }), list("outbound.leads", { cursor: "abc", params: { mode: "nope" } }), list("outbound.leads", { cursor: "50" }),
  view("ads.report", { range: "7", extra: "1" }), get("o", "/api/v/abm.work?variant=hot&variant=huge"),
  view("abm.nope"), list("abm.nope"), thing("abm.nope", "x"), ["o", "abm.tool.nope", {}],
  view("outbound.lists", {}, "x"), list("outbound.people", {}, "x"), thing("pr.journalist", "j1", "", "x"),
  view("outbound.lists", {}, "v"), list("outbound.people", {}, "v"), thing("pr.journalist", "j2", "", "v"),
  ["v", "outbound.tool.people", { role: "Head of Legal", domain: "acme.com" }],
  ["x", "outbound.tool.people", { role: "Head of Legal", domain: "acme.com" }],
  ["e", "outbound.tool.people", { role: "Head of Legal", domain: "acme.com" }],
  ["e", "abm.tool.group", {}],
  ["o", "outbound.tool.maps", "not json"],
  // The same person's company with its own ABM document.
  ["o", "frame.switchCompany", { companyId: c.mask.own }],
  view("abm.home"), view("abm.home", { since: AREA_VERSION }), view("abm.willow"), view("abm.icps"),
  ...OWN_VIEWS.map((id) => view(id)), view("abm.work", { variant: "huge" }), view("abm.accounts", { since: hash(["abm.accounts", DOC_VERSION, {}]) }),
  view("abm.signals", { since: hash(["abm.signals", DOC_VERSION, {}]) - 1 }),
  ...["acme", "bolt", "cove", "nope"].map((id) => thing("abm.group", id)), ...["warm", "close", "nope"].map((id) => thing("abm.play", id)),
  thing("abm.group", "acme", `?since=${hash(["abm.group", DOC_VERSION, "acme"])}`),
  list("abm.list.accounts"), list("abm.list.accounts", { cursor: "1" }), list("abm.list.people"), list("abm.list.group", { params: { account: "acme" } }),
  list("abm.list.group", { params: { account: "nope" } }), list("abm.list.accounts", { params: { since: hash(["abm.list.accounts", DOC_VERSION, {}]) } }),
  list("abm.list.accounts", { filter: "x", sort: "y", params: { a: "1" } }),
  ["o", "abm.tool.group", { account: "acme" }], ["o", "abm.tool.research", { q: "x" }], ["o", "abm.tool.visits", {}],
  ["v", "abm.tool.visits", {}],
  view("outbound.lists"), list("outbound.list", { params: { id: "legal-q1" } }), ["o", "outbound.tool.tech", { domain: "x.com" }],
  // A company with nothing yet: ABM is its own (empty), the other areas show the new-company profiles.
  ["o", "frame.switchCompany", { companyId: c.mask.nw }],
  ...firsts("views").map((id) => view(id)), ...OWN_VIEWS.map((id) => view(id)),
  ...firsts("lists").map((id) => list(id)),
  thing("abm.group", "acme"), thing("abm.play", "warm"), thing("pr.journalist", "j1"), thing("ads.campaign", "c1"), thing("outbound.campaign", "carriers-q1"),
  thing("linkedin.post", "soc2"), thing("outbound.person", "p1"), thing("ads.metaSet", "meta1"),
  ...firsts("actions").map((id) => ["o", id, cases.find((x) => x.kind === "actions" && x.id === id).arg ?? {}]),
];

export const tables = {
  versions: `select area, version from wh_mart.area_versions where company_id = '$C' order by area`,
  records: `select kind, key, doc from wh.records where company_id = '$C' and kind like 'table:%' order by kind`,
};
