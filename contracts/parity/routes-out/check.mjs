// Outbound's changed server routes (step 4): ICPs, set-up, plays, Review, tables, columns, sources (rowsio),
// API keys, the operator view, play requests and who builds; as owner (staff), editor, viewer and signed out, with good
// and bad input. Each row: [who, path, body, wait, method].
export { people, redirect, mask } from "../routes/common.mjs";
import { norm as common } from "../routes/common.mjs";

/** Key order isn't compared (Postgres jsonb sorts keys its own way; the screens read keys by name); fresh keys and
 *  tokens are masked. */
const sorted = (x) => Array.isArray(x) ? x.map(sorted) : x && typeof x === "object" ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, sorted(x[k])])) : x;
export const norm = (s) => JSON.stringify(sorted(JSON.parse(common(s)
  .replace(/\b(tk|gtm)_[A-Za-z0-9_-]{20,}/g, "$1_<key>")
  .replace(/"webhook_token":"[0-9a-f]+"/g, '"webhook_token":"<t>"')
  // Intended difference: the app's webhook link uses its own listening address (new URL(req.url).origin, localhost);
  // Rust uses the address the person is on, which a caller from outside can reach. The hook token is fresh per side.
  .replace(/http:\/\/(localhost|127\.0\.0\.1):3660\/api\/outbound\/hooks\/[0-9a-f]+/g, "<origin>/api/outbound/hooks/<t>"))));
import { createHash } from "node:crypto";

const ids = {};
/** Each company's own test data: two ICPs, a list with two rows and a column, a play, a source, a never-contact entry,
 *  a play request, an API key and an operator key that reaches only this company. */
export async function before(c, sql) {
  const ws = c.id;
  await sql(`delete from operators where name = $1`, [`op ${c.act}`]);
  await sql(`delete from outbound_icps where workspace_id = $1`, [ws]);
  const icps = await sql(`insert into outbound_icps (workspace_id, name, fields, position) values ($1, 'Ops leaders', '{"titles":["Head of Operations"],"countries":["US"],"employees_min":50,"employees_max":500}', 0), ($1, 'Founders', '{"titles":["Founder"]}', 1) returning id::text`, [ws]);
  const [t] = await sql(`insert into tables (workspace_id, name, brief) values ($1, 'Seed list', '{}') returning id::text`, [ws]);
  await sql(`insert into columns (table_id, key, name, kind, config, position) values ($1, 'company', 'Company', 'input', '{}', 0), ($1, 'domain', 'Domain', 'input', '{}', 1)`, [t.id]);
  const rows = await sql(`insert into rows (table_id, source, data) values ($1, 'csv', '{"company":"Acme","domain":"acme.com"}'), ($1, 'csv', '{"company":"Beta","domain":"beta.io"}') returning id::text`, [t.id]);
  const [p] = await sql(`insert into plays (workspace_id, name, template) values ($1, 'Seed play', 'tam') returning id::text`, [ws]);
  const [src] = await sql(`insert into table_sources (table_id, kind, params, every) values ($1, 'maps', '{"q":"dentists"}', 'once') returning id::text`, [t.id]);
  const [dnc] = await sql(`insert into entities (workspace_id, kind, key, attrs) values ($1, 'company', 'nope.com', '{"dnc":"yes","domain":"nope.com"}') returning id::text`, [ws]);
  await sql(`insert into play_requests (workspace_id, agent, text, by_email) values ($1, 'outbound', 'Find dentists in Ohio please', 'owner@example.com')`, [ws]);
  const key = `op_test_${c.act.replace(/\W/g, "")}`;
  await sql(`insert into operators (name, key_hash, all_clients, workspace_ids) values ($1, $2, false, array[$3::uuid])`, [`op ${c.act}`, createHash("sha256").update(key).digest("hex"), ws]);
  Object.assign(ids, { icp1: icps[0].id, icp2: icps[1].id, table: t.id, row: rows[0].id, play: p.id, src: src.id, dnc: dnc.id, key });
}

const G = (who, p) => [who, p, undefined, null, "GET"];
const P = (who, p, b) => [who, p, b, null, "POST"];
export const presses = () => [
  // ICPs: anyone reads; owners/admins change the ICP parts; counts; the setup chat's cards.
  G("o", "/api/outbound/icps"), G("v", "/api/outbound/icps"), G("x", "/api/outbound/icps"),
  G("o", "/api/outbound/icps?counts=1"),
  P("v", "/api/outbound/icps", { action: "save", icp: { id: ids.icp1, name: "x" } }),
  P("e", "/api/outbound/icps", { action: "save", icp: { id: ids.icp1, name: "Ops leaders 2", fields: { titles: ["COO"] } } }),
  P("o", "/api/outbound/icps", { action: "setup_icps", icps: [] }),
  P("o", "/api/outbound/icps", { action: "setup_icps", icps: [{ name: "Legal ops", titles: ["Legal ops"], employees_min: 50, employees_max: 200, countries: ["US"] }, { id: ids.icp2, name: "Founders", titles: [] }], offer: "Contracts" }),
  G("o", "/api/outbound/icps"),
  P("o", "/api/outbound/icps", { action: "nope" }),
  // Set-up: never-contact list, the ICP onto a row, demo lists, take one off, publish someone else's play, first list.
  G("o", "/api/outbound/setup"), G("v", "/api/outbound/setup?never=1"),
  P("v", "/api/outbound/setup", { action: "icp", icp: { titles: ["CFO"] } }),
  P("o", "/api/outbound/setup", { action: "icp", icp: { titles: ["CFO"] }, icp_id: ids.icp1 }),
  P("o", "/api/outbound/setup", { action: "icp", icp: { titles: ["CTO"] }, icp_id: "new", name: "Tech" }),
  P("o", "/api/outbound/setup", { action: "icp", icp: { titles: ["CTO"] }, icp_id: "00000000-0000-0000-0000-000000000000" }),
  P("o", "/api/outbound/setup", { action: "demo_lists" }),
  P("o", "/api/outbound/setup", { action: "dnc_remove", id: ids.dnc }),
  G("o", "/api/outbound/setup?never=1"),
  P("o", "/api/outbound/setup", { action: "publish", play_id: "00000000-0000-0000-0000-000000000000" }),
  P("o", "/api/outbound/setup", { action: "first_list", table_id: "00000000-0000-0000-0000-000000000000" }),
  P("o", "/api/outbound/setup", { action: "first_list", table_id: ids.table }),
  // Plays: the gallery, one play (its set-up question, ICPs, price), answer a question, set its ICP.
  G("o", "/api/outbound/plays?templates=1"), G("v", "/api/outbound/plays?templates=1"),
  G("o", `/api/outbound/plays/${ids.play}`), G("v", `/api/outbound/plays/${ids.play}`),
  P("v", `/api/outbound/plays/${ids.play}`, { action: "answer", field: "x", value: "y" }),
  P("o", `/api/outbound/plays/${ids.play}`, { action: "answer", field: "nope", value: "y" }),
  P("o", `/api/outbound/plays/${ids.play}`, { action: "answer", field: "industries", value: "" }),
  P("o", `/api/outbound/plays/${ids.play}`, { action: "answer", field: "industries", value: ["Legal", "SaaS"] }),
  P("o", `/api/outbound/plays/${ids.play}`, { action: "set_icp", icp_id: ids.icp2 }),
  G("o", `/api/outbound/plays/${ids.play}`),
  P("v", "/api/outbound/plays", { blank: true }), P("o", "/api/outbound/plays", { blank: true }),
  // Review: one play's plan.
  G("o", `/api/outbound/review?play=${ids.play}`), G("o", "/api/outbound/review?play=00000000-0000-0000-0000-000000000000"),
  // Tables: the list's ICP, set it, save into Accounts and People, a row that's gone.
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "icp" }),
  P("v", "/api/outbound/tableops", { table_id: ids.table, action: "icp" }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "set_icp", icp_id: "nope" }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "set_icp", icp_id: ids.icp1 }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "icp" }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "set_icp", icp_id: "none" }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "icp" }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "save_records" }),
  P("o", "/api/outbound/tableops", { table_id: ids.table, action: "row_note", row_id: "00000000-0000-0000-0000-000000000000", note: "x" }),
  P("o", "/api/outbound/tables", { name: "From ICP", icp_id: ids.icp2 }),
  P("v", "/api/outbound/tables", { name: "No" }),
  // Columns: estimate on a column, its run condition.
  G("o", `/api/outbound/columns?table_id=${ids.table}`),
  // Sources and the table's key (rowsio, was sources).
  G("o", `/api/outbound/rowsio?table_id=${ids.table}`), G("v", `/api/outbound/rowsio?table_id=${ids.table}`), G("x", `/api/outbound/rowsio?table_id=${ids.table}`),
  G("o", "/api/outbound/rowsio?table_id=nope"),
  P("v", "/api/outbound/rowsio", { table_id: ids.table, action: "rotate" }),
  P("o", "/api/outbound/rowsio", { table_id: ids.table, action: "dedupe_key", key: "domain" }),
  P("o", "/api/outbound/rowsio", { table_id: ids.table, action: "nope" }),
  P("o", "/api/outbound/rowsio", { table_id: ids.table, action: "delete_source", id: ids.src }),
  // API keys: owners and admins only; a key's budget.
  G("o", "/api/outbound/apikeys"), G("e", "/api/outbound/apikeys"), G("v", "/api/outbound/apikeys"),
  P("e", "/api/outbound/apikeys", { action: "create", name: "CI" }),
  P("v", "/api/outbound/apikeys", { action: "create", name: "CI" }),
  P("o", "/api/outbound/apikeys", { action: "create", name: "CI", role: "write", days: 30 }),
  P("o", "/api/outbound/apikeys", { action: "budget", id: "00000000-0000-0000-0000-000000000000", budget_id: null }),
  P("o", "/api/outbound/apikeys", { action: "nope" }),
  // The operator view: staff only; sign in with a key, see clients and requests, change a request.
  G("o", "/api/outbound/operator"), G("e", "/api/outbound/operator"), G("x", "/api/outbound/operator"),
  P("e", "/api/outbound/operator", { action: "sign_in", key: "x" }),
  P("o", "/api/outbound/operator", { action: "sign_in", key: "wrong" }),
  P("o", "/api/outbound/operator", { action: "grant", client_id: "x", credits: 5 }),
  // Who builds plays, play requests.
  G("o", "/api/plays/who"), G("e", "/api/plays/who"), G("x", "/api/plays/who"),
  P("o", "/api/plays/who", { team: true }), P("x", "/api/plays/who", { team: true }),
  G("o", "/api/plays/requests"), G("v", "/api/plays/requests?agent=abm"), G("x", "/api/plays/requests"),
  P("v", "/api/plays/requests", { text: "Find more dentists" }),
  P("o", "/api/plays/requests", { text: "short" }),
  P("o", "/api/plays/requests", "not json"),
  P("e", "/api/plays/requests", { agent: "abm", text: "A play for champions" }),
  // Guards: a viewer's writes are refused before the body is read.
  P("v", "/api/outbound/find", {}), P("v", "/api/outbound/find-accounts", {}), P("v", "/api/outbound/enrich", {}),
  P("v", "/api/outbound/import", {}), P("v", "/api/outbound/audiences", {}), P("v", "/api/outbound/search", {}),
  P("v", "/api/outbound/columns", { action: "estimate" }), P("v", "/api/outbound/tableops", { action: "comment" }),
  P("v", "/api/outbound/saved", { action: "list" }),
  // Bad input: wording.
  P("o", "/api/outbound/offer", { action: "nope" }), P("o", "/api/outbound/contexts", { action: "nope" }),
  P("o", "/api/outbound/segments", { table_id: "nope" }), P("o", "/api/outbound/sending", { action: "nope" }),
  P("o", "/api/outbound/plan", { action: "nope" }), P("o", "/api/outbound/waterfall", { type: "nope" }),
  G("o", "/api/outbound/waterfall"), G("o", "/api/outbound/contexts"), G("o", "/api/outbound/saved"),
];
export const tables = {
  icps: `select name, fields, archived, position from outbound_icps where workspace_id = '$C' order by position, name`,
  tables: `select name, brief - 'icp_at' - 'icp_id' as brief, brief ? 'icp_id' as has_icp from tables where workspace_id = '$C' order by name`,
  plays: `select name, template, status, spec, trigger from plays where workspace_id = '$C' order by name`,
  entities: `select kind, key, attrs from entities where workspace_id = '$C' order by kind, key`,
  requests: `select agent, text, by_email, status from play_requests where workspace_id = '$C' order by text`,
  keys: `select name, role, prefix is not null as p, created_by from api_keys where workspace_id = '$C' order by name`,
  sources: `select s.kind, s.params, s.every from table_sources s join tables t on t.id = s.table_id where t.workspace_id = '$C' order by s.kind`,
  settings: `select icp, connections, setup from outbound_settings where workspace_id = '$C'`,
};
