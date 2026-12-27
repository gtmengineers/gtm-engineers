// Agent triggers (part 3b-2b): the trigger buttons (save, test, send a test, check a page, new address,
// on/off, remove), the public hook address (forms and replies), triggers.match over CRM, reply, test and page events,
// trigger.ask (an answer, and an action that waits for Approve), pages.check against a local test page (first look,
// no change, a change), and the Schedules & triggers view.
import { createHash, createCipheriv, randomBytes } from "node:crypto";
import { createServer } from "node:http";
import { join } from "node:path";

export const people = { e: "editor3b@example.com", v: "viewer3b@example.com" };
export const kinds = ["triggers.match", "trigger.ask", "pages.check"];
export const rustTasks = ["b_run"];

// A local page to watch: each path's answer depends on how many times it was asked for (reset for each act).
const hits = {};
const line = (n) => `<p>Line ${n} of the pricing page tells a buyer what the plan includes and how it compares.</p>`;
const V1 = `<html><head><title>Watch Co pricing</title><style>p{}</style></head><body><h1>Pricing</h1><p>Starter: $49 a month</p>${[1, 2, 3, 4].map(line).join("")}<p>Updated 3 minutes ago</p><footer>© 2025 Watch Co</footer></body></html>`;
const V1b = V1.replace("Updated 3 minutes ago", "Updated 9 minutes ago");
const V2 = V1.replace("Starter: $49 a month", "Starter: $59 a month").replace("</h1>", "</h1><p>New: an Enterprise plan with SSO</p>");
const server = createServer((req, res) => {
  const p = req.url.split("?")[0];
  const n = (hits[p] = (hits[p] ?? 0) + 1);
  const html = p === "/thin" ? "<html><body><div id=app></div><p>Loading…</p></body></html>" : n === 1 ? V1 : n === 2 ? V1b : V2;
  res.writeHead(200, { "content-type": "text/html; charset=utf-8" });
  res.end(html);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
server.unref();
const port = server.address().port;
export const appWorker = { env: { PAGE_HOOK_PORT: String(port), PAGE_HOOK_PA: process.env.PARITY_PA }, imports: [join(import.meta.dirname, "pagehook.mjs")] };
export const rustWorkerEnv = { PAGE_WATCH_TEST_DIAL: `127.0.0.1:${port}` };

// Hook addresses made here, sealed the app's way (ABM_SECRET_KEY), so both sides read the same kind of seal.
const KEY = createHash("sha256").update("replay-abm-secret-key-0000000000000000").digest();
const b64url = (b) => b.toString("base64url");
function seal(v) {
  const iv = randomBytes(12), c = createCipheriv("aes-256-gcm", KEY, iv);
  const body = Buffer.concat([c.update(JSON.stringify(v), "utf8"), c.final()]);
  return [iv, c.getAuthTag(), body].map(b64url).join(".");
}
const token = () => `th_${randomBytes(24).toString("base64url")}`;
const sha = (s) => createHash("sha256").update(s).digest("hex");

export async function mask(id, sql) {
  const b = await sql(`select id, paused from spend_budgets where company_id = $1 and not catch_all order by paused`, [id]);
  return { bud: b.find((x) => !x.paused)?.id, bp: b.find((x) => x.paused)?.id };
}
export async function before(c, sql) {
  for (const k of Object.keys(hits)) delete hits[k];
  c.tok1 = token(); c.tok2 = token(); c.tok5 = token();
  const T = (id, name, event, filters, then, o = {}) => ({ id, name, event, filters, then, cap: o.cap ?? 20, on: o.on ?? true, tok: o.tok ?? null, age: o.age });
  const ts = [
    T("trg_hook1", "Form to Search", "webhook", { contains: "VP", field: "job_title" }, { kind: "ask", agent: "search", say: "Tell me who this is" }, { tok: c.tok1, age: 9 }),
    T("trg_reply1", "Replies to Outbound", "reply", { intents: ["meeting", "interested"] }, { kind: "ask", agent: "outbound", say: "Draft a reply to them" }, { tok: c.tok2, age: 8 }),
    T("trg_deal1", "Demo deals", "crm.deal.stage", { stages: ["Demo booked"], minAmount: 1000 }, { kind: "ask", agent: "chief", say: "add acme9.com as a competitor" }, { cap: 1, age: 7 }),
    T("trg_hook2", "Picky form", "webhook", { contains: "zzz" }, { kind: "ask", agent: "search", say: "x" }, { on: false, tok: c.tok5, age: 6 }),
    T("trg_page1", "Pricing watch", "page.changed", { url: "http://watch.trg-test.example/page" }, { kind: "ask", agent: "search", say: "What changed on their pricing?" }, { age: 5 }),
    T("pb:pf", "No page PB", "page.changed", { url: "" }, { kind: "playbook", id: "pf" }, { on: false, age: 4 }),
  ];
  for (const t of ts) {
    await sql(`insert into agent_triggers (company_id, id, name, event, filters, then_do, daily_cap, enabled, created_by, enabled_at, hook_hash, hook_sealed, created_at, updated_at)
      values ($1, $2, $3, $4, $5, $6, $7, $8, 'seed', case when $8 then now() - interval '2 hours' end, $9, $10, now() - make_interval(mins => $11), now() - interval '1 day')`,
      [c.id, t.id, t.name, t.event, JSON.stringify(t.filters), JSON.stringify(t.then), t.cap, t.on, t.tok && sha(t.tok), t.tok && seal(t.tok), t.age]);
  }
  const E = (kind, source, ref, data, at) => sql(`insert into trigger_events (company_id, kind, source, ref, data, at) values ($1, $2, $3, $4, $5, now() - $6::interval)`, [c.id, kind, source, ref, JSON.stringify(data), at]);
  await E("crm.deal.stage", "hubspot", "d1", { name: "Acme", stage: "appt", from: "new", amount: 5000, currency: "USD" }, "50 seconds");
  await E("crm.deal.stage", "hubspot", "d2", { name: "Beta", stage: "appt", amount: 9000, currency: "EUR" }, "40 seconds");
  await E("crm.deal.stage", "zoho", "d3", { name: "Small", stage: "Demo booked", amount: 500 }, "35 seconds");
  await E("crm.deal.won", "hubspot", "d4", { name: "Gamma", amount: 12000.6, currency: null }, "30 seconds");
  await E("reply", "instantly", "r1", { subject: { email: "pat@corp.io", name: "Pat", domain: "corp.io" }, intent: "meeting", text: "Thursday works", app: "instantly" }, "25 seconds");
  await E("crm.deal.stage", "hubspot", "d6", { name: "Old", stage: "appt", amount: 5000 }, "2 days");
  await E("crm.deal.stage", "hubspot", "d7", { name: "Test", stage: "appt", amount: 5000, test: true }, "20 seconds");
  await E("crm.deal.stage", "hubspot", "d8", { name: "Before", stage: "appt", amount: 5000 }, "3 hours");
  await E("crm.deal.lost", "hubspot", "d9", { name: "Lost Co", amount: null }, "15 seconds");
}

const agentTrigger = (c, x) => ({ event: "webhook", agent: "search", say: "Look into it", ...x });
export const presses = (c) => [
  ["v", "chief.saveAgentTrigger", agentTrigger(c, {})],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { event: "bogus" })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { agent: "" })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { say: "  " })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { event: "page.changed", url: "localhost" })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { event: "crm.deal.created", agent: "abm", say: "Look at this deal. Then more", stages: ["appt", " x ", ""], minAmount: "2500", dailyCap: 3, budgetId: c.mask.bud, enabled: true })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { dailyCap: 900 })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { trigger: "pb:pw" })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { trigger: "bad id!" })],
  ["o", "chief.saveAgentTrigger", agentTrigger(c, { budgetId: "nope" })],
  ["e", "chief.saveAgentTrigger", agentTrigger(c, { event: "reply", agent: "outbound", say: "Handle replies\nwell", intents: ["meeting", "bogus", "meeting"], name: "  ", dailyCap: "7" })],
  ["e", "chief.saveAgentTrigger", agentTrigger(c, { trigger: "trg_hook2", name: "Picky form", contains: "zzz", field: "", dailyCap: 2.5 })],
  ["o", "chief.setPlaybookTrigger", { id: "pw", event: "page.changed", url: "http://watch.trg-test.example/page2#top", contains: "zzz-never", enabled: true, dailyCap: 5, budgetId: c.mask.bud }, "wait"],
  ["o", "chief.setPlaybookTrigger", { id: "pe", event: "page.changed", url: "http://watch.trg-test.example/thin", enabled: true }, "wait"],
  ["o", "chief.setPlaybookTrigger", { id: "nope", event: "webhook" }],
  ["o", "chief.setPlaybookTrigger", { id: "goalpb", event: "webhook" }],
  ["o", "chief.setPlaybookTrigger", { id: "pd", event: "nope" }],
  ["o", "chief.setPlaybookTrigger", { id: "pd", event: "crm.deal.won", dailyCap: 0 }],
  ["e", "chief.setPlaybookTrigger", { id: "pd", event: "crm.deal.won", minAmount: 100, budgetId: c.mask.bp }],
  ["o", "chief.testPlaybookTrigger", { id: "pd" }],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_hook1" }],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_reply1" }],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_page1" }],
  ["o", "chief.testPlaybookTrigger", { id: "pe" }],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_gone" }],
  ["o", "chief.sendTestHook", { trigger: "trg_hook1" }],
  ["o", "chief.sendTestHook", { trigger: "trg_reply1" }],
  ["o", "chief.sendTestHook", { trigger: "trg_hook2" }],
  ["o", "chief.sendTestHook", { trigger: "trg_deal1" }],
  ["x", `/api/hooks/${c.tok1}`, { name: "Al Smith", email: "al@acme.io", job_title: "VP Ops", answers: [{ q: "size", a: "50" }] }, "wait"],
  ["x", `/api/hooks/${c.tok1}`, { name: "Bo", email: "bo@gmail.com", job_title: "Intern" }, "wait"],
  ["x", `/api/hooks/${c.tok1}`, "name=Cy&job_title=VP%20Sales&website=www.cy.io", "wait", "POST", { "content-type": "application/x-www-form-urlencoded" }],
  ["x", `/api/hooks/${c.tok1}`, "name=Dee&job_title=intern", null, "POST"],
  ["x", `/api/hooks/${c.tok1}`, "[]"],
  ["x", `/api/hooks/${c.tok1}`, "  {broken"],
  ["x", "/api/hooks/th_short", { a: 1 }],
  ["x", "/api/hooks/th_ABCDEFGHIJKLMNOPQRSTUVWXYZ012345", { a: 1 }],
  ["x", `/api/hooks/${c.tok2}`, { message: "Please remove me from your list", email: "z@corp.io" }, "wait"],
  ["x", `/api/hooks/${c.tok2}`, { reply_text: "<p>Sure, call me Monday</p>\nOn Mon, Dec 1, 2026 Ann wrote:\n> hi", lead: { email: "k@gmail.com", first_name: "Kay" } }, "wait"],
  ["x", `/api/hooks/${c.tok2}`, { foo: "bar" }],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_deal1" }],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_hook1" }],
  ["o", "chief.checkPlaybookPage", { trigger: "trg_hook1" }],
  ["o", "frame.decideWork", { id: "w.pc1" }, "wait"],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_page1" }],
  ["o", "frame.decideWork", { id: "w.pc2" }, "wait"],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_page1" }],
  ["o", "frame.decideWork", { id: "w.pc3" }, "wait"],
  ["o", "chief.testPlaybookTrigger", { trigger: "trg_page1" }],
  ["o", "chief.checkPlaybookPage", { id: "pe" }],
  ["o", "chief.newHookAddress", { trigger: "trg_hook2" }],
  ["o", "chief.newHookAddress", { trigger: "trg_nope" }],
  ["x", `/api/hooks/${c.tok5}`, { a: 1 }],
  ["o", "chief.setTriggerOn", { trigger: "pb:pf", on: true }],
  ["o", "chief.setTriggerOn", { trigger: "trg_gone", on: true }],
  ["v", "chief.setTriggerOn", { trigger: "pb:pd", on: true }],
  ["o", "chief.setTriggerOn", { trigger: "pb:pd", on: true }],
  ["o", "chief.setTriggerOn", { trigger: "trg_hook1", on: false }],
  ["e", "chief.removePlaybookTrigger", { trigger: "trg_hook2" }],
  ["o", "chief.removePlaybookTrigger", { id: "pe" }],
  ["o", "/api/v/chief.triggers", undefined, null, "GET"],
  ["v", "/api/v/chief.triggers", undefined, null, "GET"],
];
export function norm(s) {
  return s.replace(/th_[A-Za-z0-9_-]{20,60}/g, "th_<t>")
    .replace(/trg_[a-z0-9]{10,}/g, "trg_<id>")
    .replace(/bud_[a-z0-9]{10,}/g, "bud_<catch-all>")
    .replace(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{3}Z/g, "<time>")
    .replace(/"version":\d+/g, '"version":0')
    .replace(/:\d{13}\b/g, ":<ms>");
}
export const tables = {
  triggers: `select id, name, event, filters, then_do, daily_cap, budget_id, enabled, enabled_at is not null as ea, created_by, hook_hash is not null as hook, hook_sealed is not null as sealed from agent_triggers where company_id = '$C' order by event, name`,
  runs: `select trigger_id, state, note, job_id is not null as job from trigger_runs where company_id = '$C' order by trigger_id, note`,
  events: `select kind, source, ref, data, processed_at is not null as processed from trigger_events where company_id = '$C' order by kind, source, data::text`,
  watches: `select trigger_id, url, reader, title, body, checked_at is not null as checked, changed_at is not null as changed, error from page_watches where company_id = '$C' order by trigger_id`,
  jobs: `select kind, why, input, state, progress, note, error, provider, cost_usd::float as cost, attempts, created_by::text from jobs where company_id = '$C' and created_at > now() - interval '1 hour' order by created_at, kind, input::text`,
  needs: `select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, action, alt_action, done_at is not null as done from needs_attention where company_id = '$C' order by grp, title, id`,
  budgets: `select name, catch_all, paused from spend_budgets where company_id = '$C' order by name`,
};
