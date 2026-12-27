// Golden vectors for the Rust port of lib/abm-run.ts / abm-graph.ts (run with TZ=UTC).
// Usage, from the Node app root (.pa-ref): tsx gen-abm-run.mts out.json. Ticks run live (the worker's runTick(…, true)).
import { writeFileSync } from "node:fs";
const L = process.cwd() + "/lib";
const F = await import(`${L}/abm-flow.ts`);
const R = await import(`${L}/abm-run.ts`);
const G = await import(`${L}/abm-graph.ts`);
const E = await import(`${L}/abm-engine.ts`);

// Deterministic randomness, recorded as JS toString(36) strings.
let seed = 12345; let rand: string[] = [];
Math.random = () => { seed = (seed * 1103515245 + 12345) % 2147483648; const v = (seed + 0.5) / 2147483648; rand.push(v.toString(36)); return v; };
let NOW = Date.parse("2026-12-14T09:00:00.000Z");
const realNow = Date.now; Date.now = () => NOW;
void realNow;
const D = 864e5;
const at = (days: number) => new Date(NOW - days * D).toISOString();
const clone = <T,>(x: T): T => JSON.parse(JSON.stringify(x));

const out: any = { steps: [], shapes: [], changes: [], templates: null, fromTemplate: [] };
function step(name: string, doc: any, fn: (d: any) => unknown) {
  const before = clone(doc); rand = [];
  const ret = fn(doc);
  out.steps.push({ name, now: NOW, before, rand: [...rand], after: clone(doc), ret: ret === undefined ? null : ret });
}

function person(id: string, name: string, title: string, role?: string, email?: string, extra: any = {}) {
  return { id, name, title, ...(role ? { role } : {}), source: "Search", ...(email ? { email } : {}), engagement: "none", ...extra };
}
function sig(id: string, days: number, kind: string, what: string, o: any = {}) { return { id, at: at(days), kind, what, source: "web", who: o.who ?? "Someone", ...o }; }
function account(id: string, name: string, stage: string, o: any = {}) {
  const a = F.startAccount({ name, domain: `${id}.com`, starts: stage, owner: o.owner ?? "Tom H.", why: "fits", industry: "Software", employees: 200 }, { by: "Maya", quarter: "Q4" });
  a.id = id; a.history = [{ to: stage, at: at(20), why: "fits", by: "Agent" }]; a.seenAt = at(1);
  return { ...a, ...o };
}

function baseDoc(opts: { linkedin: boolean; mail: any; slack: boolean }) {
  const d: any = F.emptyFlow("Maya");
  d.plan.from = "Oct 1"; d.plan.to = "Dec 31"; d.plan.quarter = "Q4";
  d.setup.done = true; d.setup.step = 5;
  d.setup.connected = { hubspot: false, slack: opts.slack, tag: true, linkedin: opts.linkedin };
  if (opts.mail) d.setup.mailTools = opts.mail;
  d.accounts = [
    account("acme", "Acme Corp", "interested", { priority: "1:1", latest: "Visited pricing twice",
      people: [person("p1", "Jane Doe", "Head of Ops", "Champion", "jane@acme.com", { linkedin: "https://linkedin.com/in/jane" }), person("p2", "Raj Patel", "CFO", "Economic buyer", "raj@acme.com"), person("p3", "Lee Wong", "CTO", "Technical")],
      signals: [sig("s1", 2, "pricing", "Visited pricing", { personId: "p1", who: "Jane Doe", role: "Champion" }), sig("s2", 3, "pricing", "Visited pricing", { personId: "p2", who: "Raj Patel", role: "Economic buyer" }),
        sig("s3", 1, "ad", "Clicked an ad", { role: "none" }), sig("s4", 4, "other", "Liked a post on compare tools", { personId: "p1", who: "Jane Doe", role: "Champion", tag: "engaged_post" }),
        sig("s5", 2, "content", "Downloaded the report", { personId: "p1", who: "Jane Doe", role: "Champion" })] }),
    account("beta", "Beta Inc", "aware", { owner: "–", people: [person("q1", "Ann Lee", "Ops Manager", "User", "ann@beta.com")],
      signals: [sig("t1", 5, "ad", "Clicked an ad", { role: "none" }), sig("t2", 6, "found", "Raised a Series B", {}), sig("t3", 10, "hiring", "Hiring a Head of Ops", {})] }),
    account("gamma", "Gamma LLC", "target", { priority: "1:few", people: [], signals: [] }),
    account("delta", "Delta Co", "opportunity", { deal: { amount: 30000, opened: at(10) }, people: [person("r1", "Bo Kim", "COO", "Economic buyer", "bo@delta.com")] }),
    account("eps", "Epsilon", "aware", { latest: "", people: [person("e1", "Ivy Chen", "Director of Ops", "Champion", "ivy@eps.com", { joined: { at: at(5), from: "Old Co" } }), person("e2", "Max Roe", "IT Manager", "Technical", "max@eps.com", { joined: { at: at(50), from: "Prior", usedUs: true } })],
      signals: [sig("u1", 1, "pricing", "Pricing", { personId: "e1", who: "Ivy Chen", role: "Champion" }), sig("u2", 2, "pricing", "Pricing", { personId: "e2", who: "Max Roe", role: "Technical" }), sig("u3", 3, "demo", "Asked for a demo", { personId: "e1", who: "Ivy Chen", role: "Champion" }),
        sig("u4", 20, "other", "Blog", {}), sig("u5", 4, "content", "Read the vs page", { role: "anonymous" }), { ...sig("u6", 1, "other", "On the list", {}), tag: "event", eventAt: new Date(NOW + 10 * D).toISOString() }] }),
  ];
  d.pages = [{ id: "pg1", name: "Acme page", stage: "interested", kind: "1:1", accountId: "acme", accounts: 1, status: "waiting", h1: "", sub: "", cta: "", proof: "", uses: [], visits: 0, visitors: [] }];
  d.campaigns = [{ id: "c-int", name: "Interested · LinkedIn", stage: "interested", daily: 30, status: "ready", impressions: 0, clicks: 0, spend: 0, li: { objective: "visits" } },
    { id: "c-aw", name: "Aware · LinkedIn", stage: "aware", daily: 30, status: "live", impressions: 0, clicks: 0, spend: 0, li: { objective: "visits" }, linkedin: { state: "active", account: "1", currency: "USD", at: at(3) } }];
  return d;
}

let n = 0; const nid = () => `n${++n}`;
function customGraph() {
  const N = (id: string, kind: string, o: any = {}) => ({ id, kind, x: 0, y: 0, ...o });
  const nodes = [
    N("st", "start", { start: { stage: true, picked: ["gamma"], only: "all", leaveDays: 45, signals: ["pricing"] } }),
    N("r", "do", { tpl: "research" }), N("if1", "if", { cond: "roles", n: 2 }),
    N("pe", "do", { tpl: "people" }), N("au", "do", { tpl: "aud" }), N("pg", "do", { tpl: "page", who: "Your AI", uses: ["proof"] }),
    N("w", "wait", { until: "visit", days: 3 }), N("ml", "do", { tpl: "mail", mail: { kind: "gift", role: "Economic buyer", message: "Hi {first_name}, for {company}", gift: { id: "g1", name: "Coffee", price: 25 } } }), N("sp", "stop"),
    N("cr", "do", { tpl: "crm", crm: { who: "marketing", text: "" } }), N("pr", "do", { tpl: "program" }), N("tl", "do", { tpl: "tell" }), N("li", "do", { tpl: "linkedin", task: "message" }),
    N("po", "do", { tpl: "post" }), N("bf", "do", { tpl: "brief" }), N("iv", "do", { tpl: "invite" }), N("ad", "do", { tpl: "ads" }),
    N("em", "do", { tpl: "email", email: { roles: [], angle: "x", who: "signal" }, uses: ["post"] }), N("cs", "do", { tpl: "case", onlyIf: ["noEb"] }), N("ws", "wait", { until: "days", days: 2 }), N("sp2", "stop"),
  ];
  const E = (f: string, t: string, label?: string) => ({ id: nid(), from: f, to: t, ...(label ? { label } : {}) });
  const edges = [E("st", "r"), E("r", "if1"), E("if1", "pe", "yes"), E("pe", "au"), E("au", "pg"), E("pg", "w"), E("w", "ml"), E("ml", "sp"),
    E("if1", "cr", "no"), E("cr", "pr"), E("pr", "tl"), E("tl", "li"), E("li", "po"), E("po", "bf"), E("bf", "iv"), E("iv", "ad"), E("ad", "em"), E("em", "cs"), E("cs", "ws"), E("ws", "sp2")];
  return { nodes, edges };
}

function playsFor(d: any) {
  const plays: any[] = [];
  for (const t of G.PLAY_TEMPLATES) plays.push({ id: `t-${t.key}`, name: t.name, stage: t.stage, stops: "", on: false, steps: [], cells: {}, graph: G.graphFromTemplate(t), version: 1 });
  plays.push({ id: "custom", name: "Custom play", stage: "interested", stops: "", on: false, steps: [], cells: {}, graph: customGraph(), version: 1 });
  const cg2 = customGraph(); cg2.nodes[2] = { ...cg2.nodes[2], cond: "pricing", n: 1 };
  plays.push({ id: "custom2", name: "Custom aware", stage: "aware", stops: "", on: false, steps: [], cells: {}, graph: cg2, version: 2, graphs: { "1": customGraph() } });
  const sched = G.graphFromTemplate(G.PLAY_TEMPLATES.find((t: any) => t.key === "news")!); (sched.nodes[0] as any).start.schedule = "Every Monday"; (sched.nodes[0] as any).start.stage = true;
  plays.push({ id: "sched", name: "Monday news", stage: "aware", stops: "", on: false, steps: [], cells: {}, graph: sched, version: 1 });
  d.plays = [...d.plays, ...plays];
}

// People act: approvals, skips, sent mail, a page live (round r varies which).
function approve(d: any, r: number) {
  for (const p of d.plays) for (const row of Object.values(p.cells ?? {})) for (const [k, c] of Object.entries(row as any)) if ((c as any).state === "wait" && (k.startsWith("po") || k.startsWith("bri") || r === 2)) (c as any).state = "ok";
  (d.asks ?? []).forEach((k: any, i: number) => { if (k.status !== "writing" && k.status !== "waiting") return; const m = (i + r) % 3; k.status = m === 0 ? "approved" : m === 1 ? "skipped" : k.status; if (k.kind === "page" && i % 2) k.link = "https://x.test/a"; if (k.status === "skipped") k.note = "Not now"; });
  (d.mail ?? []).forEach((m: any, i: number) => { if (m.status !== "waiting") return; m.status = (i + r) % 2 ? "skipped" : "sent"; if ((i + r) % 2) m.note = "Changed mind"; });
  if (d.pages[0] && r === 0) d.pages[0].status = "live";
}
for (const [label, opts] of [["full", { linkedin: true, mail: { lob: "test", goody: "live" }, slack: true }], ["bare", { linkedin: false, mail: null, slack: false }], ["postcard", { linkedin: true, mail: { postgrid: "live", thanks: "live" }, slack: false }]] as const) {
  NOW = Date.parse("2026-12-14T09:00:00.000Z");
  const d: any = baseDoc(opts as any); playsFor(d);
  d.rules = E.DEFAULT_RULES;
  const first = d.plays.findIndex((p: any) => p.graph);
  step(`${label}: goLive`, d, (x) => { x.plays.forEach((p: any, i: number) => { if (p.graph) R.goLive(x, p, i !== first + 3, NOW); }); });
  step(`${label}: tick 1`, d, (x) => R.runTick(x, NOW, true));
  approve(d, 0);
  NOW += D;
  d.accounts[1].signals.push(sig("t9", 0, "pricing", "Pricing", { personId: "q1", who: "Ann Lee", role: "User" }));
  step(`${label}: tick 2`, d, (x) => R.runTick(x, NOW, true));
  approve(d, 1);
  NOW += 4 * D;
  step(`${label}: tick 3`, d, (x) => R.runTick(x, NOW, true));
  approve(d, 2);
  step(`${label}: tick 3b`, d, (x) => R.runTick(x, NOW, true));
  d.accounts[0].stage = "sales"; d.accounts[2].deal = { amount: 1, opened: new Date(NOW).toISOString() };
  d.accounts.splice(4, 1);
  NOW += 2 * D;   // the next Monday
  step(`${label}: tick 4`, d, (x) => R.runTick(x, NOW, true));
  NOW += 50 * D;
  step(`${label}: tick 5`, d, (x) => R.runTick(x, NOW, true));
}
// A doc without rules and a play off: nothing happens.
{
  NOW = Date.parse("2026-12-15T05:00:00.000Z");
  const d: any = baseDoc({ linkedin: false, mail: null, slack: false }); playsFor(d);
  d.plays[6].on = true; d.plays[7].on = true; d.plays[7].skip = ["acme", "zzz"];
  const s = d.plays.find((p: any) => p.id === "sched"); s.on = true;
  step("norules: tick early", d, (x) => R.runTick(x, NOW, true));
  NOW = Date.parse("2026-12-21T09:30:00.000Z");
  step("norules: monday", d, (x) => R.runTick(x, NOW, true));
  step("norules: monday again", d, (x) => R.runTick(x, NOW, true));
  NOW = Date.parse("2027-01-01T08:00:00.000Z"); (d.plays.find((p: any) => p.id === "sched").graph.nodes[0] as any).start.schedule = "First of the month";
  step("norules: first of month", d, (x) => R.runTick(x, NOW, true));
}

// graphShape and templates.
out.templates = G.PLAY_TEMPLATES;
for (const t of G.PLAY_TEMPLATES) { rand = []; const g = G.graphFromTemplate(t); out.fromTemplate.push({ key: t.key, rand: [...rand], graph: g, shape: G.graphShape(g) }); }
const cg = customGraph();
out.shapes.push({ graph: cg, shape: G.graphShape(cg) });
out.shapes.push({ graph: { nodes: [], edges: [] }, shape: G.graphShape({ nodes: [], edges: [] }) });
out.shapes.push({ graph: { nodes: [{ id: "a", kind: "do", tpl: "tell" }, { id: "b", kind: "start", start: {} }, { id: "c", kind: "stop" }], edges: [{ id: "e", from: "b", to: "a" }, { id: "f", from: "x", to: "c" }] }, shape: "" });
out.shapes[2].shape = G.graphShape(out.shapes[2].graph);

// customerPlayChange.
{
  const d: any = F.emptyFlow("Maya"); playsFor(d);
  const C = (name: string, before: any, after: any) => out.changes.push({ name, before, after, why: G.customerPlayChange(before, after) });
  C("new doc", null, d);
  C("same", d, clone(d));
  const a1 = clone(d); a1.plays.push({ id: "fresh", name: "x", stage: "aware", stops: "", on: false, steps: [], cells: {}, gdraft: G.graphFromTemplate(G.PLAY_TEMPLATES[3]) }); C("add ready-made", d, a1);
  const a2 = clone(d); a2.plays.push({ id: "blank", name: "x", stage: "aware", stops: "", on: false, steps: [], cells: {}, gdraft: customGraph() }); C("add custom", d, a2);
  const a3 = clone(d); a3.plays.find((p: any) => p.id === "custom").graph.nodes[1].tpl = "people"; C("change block", d, a3);
  const a4 = clone(d); for (const nd of a4.plays.find((p: any) => p.id === "custom").graph.nodes) { nd.x += 5; nd.y = 9; } C("move blocks", d, a4);
  const a5 = clone(d); a5.plays = a5.plays.filter((p: any) => p.id !== "custom"); C("remove play", d, a5);
  const a6 = clone(d); a6.plays[0].graph = G.graphFromTemplate(G.PLAY_TEMPLATES[0]); C("draw default play", d, a6);
  const a7 = clone(d); a7.plays.find((p: any) => p.id === "custom").graph.nodes[0].start.signals = ["hot"]; a7.plays.find((p: any) => p.id === "custom").on = true; C("start settings", d, a7);
  const a8 = clone(d); a8.plays.find((p: any) => p.id === "custom").gdraft = customGraph(); a8.plays.find((p: any) => p.id === "custom").gdraft.edges.pop(); C("draft edge removed", d, a8);
  const a9 = clone(d); const pc = a9.plays.find((p: any) => p.id === "custom"); pc.gdraft = clone(pc.graph); pc.graph = clone(pc.graph); C("publish draft same", d, a9);
  C("started over", d, { plays: [{ id: "other", graph: customGraph() }] });
}
writeFileSync(process.argv[2]!, JSON.stringify(out, null, 1));
console.log("steps", out.steps.length, "changes", out.changes.map((c: any) => `${c.name}=${c.why}`).join("; "));
