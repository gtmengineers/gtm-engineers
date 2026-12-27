// ABM plays that run: a published play's triggers start one run per account, each run stays on the version it
// started with and walks the canvas (Do, If, Wait until, Stop), and every block it passes is written to the run's log
// (what it did, credits, why a branch). Approvals reuse the play's cells (a "wait" cell is on Home's Approve list;
// approving it turns it "ok" and the run moves on). Pure: the demo store ticks it in the browser, the live worker ticks
// it on the company's document (pipeline/abm-flow/sync.ts). No React, no server imports.
import { STAGES, STAGE_LABEL, DAY, missingRoles, uid, type AbmFlow, type Account, type MailItem, type MailVia, MAIL_KIND, type Play, type Stage } from "./abm-flow";
import { condText, inPlay, meets, startOf, type GNode, type Graph } from "./abm-graph";

export type RunStatus = "running" | "yes" | "waiting" | "done" | "stopped" | "failed";
export type RunStep = { node: string; label: string; at: string; out: string; credits?: number; why?: string; ok: boolean };
export type PlayRun = {
  id: string; accountId: string; version: number; status: RunStatus; queue: string[]; seen: string[]; path: string[]; steps: RunStep[];
  started: string; updated: string; waitFrom?: string; note?: string; by?: "trigger" | "publish" | "hand" | "schedule";
  /** A run from the older account plays, copied in when the play moved; read-only. */
  before?: boolean; accountName?: string;
};
/** `past`: the older account play's runs, carried over at the move. Never ticked, never counted for re-entry. */
export type RunState = { runs?: PlayRun[]; liveAt?: string; skip?: string[]; schedAt?: string; past?: PlayRun[] };

/** What each Do block is, what it costs and whether a person approves it (the same names as the canvas library). */
export const BLOCK: Record<string, { name: string; credits: number; yes?: "you" | "rep" | "mail"; liveNote?: string }> = {
  people: { name: "Find people", credits: 6 }, research: { name: "Research", credits: 4 },
  aud: { name: "Ad audience", credits: 0 }, ads: { name: "LinkedIn ads", credits: 0 },
  page: { name: "Page", credits: 3, yes: "you" }, case: { name: "Business case page", credits: 3, yes: "you" },
  post: { name: "Rep post", credits: 1, yes: "rep" }, brief: { name: "Brief for the rep", credits: 1, yes: "rep" },
  email: { name: "Email", credits: 1, yes: "you" }, linkedin: { name: "LinkedIn task", credits: 0 }, crm: { name: "Update HubSpot", credits: 0 }, program: { name: "1:1 program", credits: 0 },
  mail: { name: "Mail", credits: 0, yes: "mail" }, invite: { name: "Event invite", credits: 0, yes: "mail" }, tell: { name: "Tell the rep", credits: 0 },
};
const MAX_RUNS = 400;
const iso = (t: number) => new Date(t).toISOString();
const ms = (s?: string) => (s ? new Date(s).getTime() : 0);

/** Do blocks → the play's step keys (Runs columns), the same way publishing names them. */
export function stepKeys(g: Graph): Record<string, string> {
  const st = startOf(g); if (!st) return {};
  const seen = new Set<string>(); const out: Record<string, string> = {}; const done = new Set<string>(); const q = [st.id];
  while (q.length) {
    const id = q.shift()!; if (done.has(id)) continue; done.add(id);
    const x = g.nodes.find((y) => y.id === id);
    if (x?.kind === "do") { let k = x.tpl ?? x.id; while (seen.has(k)) k += "2"; seen.add(k); out[x.id] = k; }
    for (const e of g.edges.filter((y) => y.from === id)) q.push(e.to);
  }
  return out;
}
export const nodeLabel = (x: GNode) => x.kind === "do" ? BLOCK[x.tpl ?? ""]?.name ?? "Do" : x.kind === "if" ? `If · ${condText(x)}` : x.kind === "wait" ? `Wait until ${x.until === "days" ? `${x.days ?? 2} days pass` : `${x.until === "visit" ? "a visit" : x.until === "reply" ? "a reply" : "an ad click"} or ${x.days ?? 7} days`}` : x.kind === "stop" ? "Stop" : "Start";

/** Why a run ends on its own: the account moved past the play's stage, a deal opened, or someone replied. */
function stopWhy(s: AbmFlow, p: Play, a: Account | undefined, r: PlayRun): string | null {
  if (!a) return "No longer a target account";
  if (a.paused) return `Paused by ${a.paused.by}`;
  if (STAGES.indexOf(a.stage) > STAGES.indexOf(p.stage)) return `Moved to ${STAGE_LABEL[a.stage]}`;
  if (a.deal && ms(a.deal.opened) >= ms(r.started)) return "A deal opened";
  if ((a.signals ?? []).some((x) => x.kind === "demo" && ms(x.at) >= ms(r.started))) return "They replied or asked for a demo";
  return null;
}

/** One Do block, for real on the account (demo outcomes; live notes what connects next). Returns the log line, and
 *  whether the run now waits for a person's yes. */
function doBlock(s: AbmFlow, p: Play, a: Account, x: GNode, key: string, now: number, live: boolean, dry: boolean): { out: string; credits: number; wait?: boolean; skip?: string } {
  const b = BLOCK[x.tpl ?? ""] ?? { name: "Do", credits: 0 };
  const cell = (state: "ok" | "wait" | "run" | "off", v: string, sub?: string) => { if (!dry) (p.cells[a.id] ??= {})[key] = { state, v, s: sub }; };
  if (x.onlyIf?.length) { const miss = x.onlyIf.find((k) => !meets(s.rules!, s, a, k)); if (miss) { cell("off", "Skipped", "Only run if: not met"); return { out: "Skipped: its “only run if” isn’t met", credits: 0, skip: "only run if" }; } }
  switch (x.tpl) {
    case "research": {
      if (!dry && !live) a.findings.unshift({ id: `${a.id}-f${uid()}`, at: iso(now), source: "web", title: `Research check from “${p.name}”`, detail: "Site, news and jobs looked at", why: "" });
      if (!dry && live) a.checkAsked ??= iso(now);   // the worker runs the research check right after this tick
      cell(live ? "run" : "ok", live ? "Checking" : "Done", live ? "The report lands in a few minutes" : "Findings saved");
      return { out: live ? "Research check asked · the report lands on the account in a few minutes" : "Research done · findings saved on the account", credits: b.credits };
    }
    case "people": {
      const miss = missingRoles(a).slice(0, 3);
      if (!dry && live && miss.length) a.peopleAsked = { roles: miss, at: iso(now), play: p.name };   // the worker searches (credits) and adds them
      cell(miss.length && live ? "run" : "ok", miss.length ? (live ? "Searching" : `${miss.length} roles`) : "Complete", miss.length ? `Looking for: ${miss.join(", ")}` : "Every buying role filled");
      return { out: miss.length ? `Looking for ${miss.join(", ").toLowerCase()}${live ? " · they're added to the buying group as they're found" : ""}` : "Buying group already complete", credits: miss.length ? Math.min(b.credits, miss.length * 2) : 0 };
    }
    case "aud": case "ads": {
      if (!s.setup.connected.linkedin) { cell("off", "Waits", "LinkedIn Ads not connected"); return { out: "Skipped: LinkedIn Ads isn’t connected", credits: 0, skip: "linkedin" }; }
      // The stage's campaign targets every account in the stage, so the account is in it once it exists. The LinkedIn
      // draft is made or updated (no spend); launching stays a person's click.
      let c = s.campaigns.find((y) => y.stage === p.stage && !y.accountId && !y.industry);
      if (!c && !dry) { c = { id: `ca-${p.stage}-${uid()}`, name: `${STAGE_LABEL[p.stage]} · from plays`, stage: p.stage, daily: 25, status: "ready", impressions: 0, clicks: 0, spend: 0 }; s.campaigns.push(c); }
      const name = c?.name ?? `${STAGE_LABEL[p.stage]} · from plays`;
      if (c?.linkedin && ["active", "paused"].includes(c.linkedin.state)) { cell("ok", "In the campaign", "Running on LinkedIn"); return { out: `In “${name}”, running on LinkedIn · it joins when you press “Add new companies on LinkedIn” on the campaign`, credits: 0 }; }
      if (!c?.li) { if (!dry && c && x.tpl === "ads") c.status = "waiting"; cell("ok", "Set it up once", name); return { out: `“${name}” needs setting up once (objective and ad) · after that the play keeps its companies up to date`, credits: 0 }; }
      if (!dry && live) c.pushAsked = iso(now);
      if (!dry && x.tpl === "ads" && c.status !== "live") c.status = "waiting";
      cell("ok", live ? "Updating the draft" : "In the campaign", x.tpl === "ads" ? "You launch it" : name);
      return { out: `${a.name} is in “${name}”${live ? " · its LinkedIn draft is updated, nothing spends" : ""}${x.tpl === "ads" ? " · you launch it" : ""}`, credits: 0 };
    }
    case "page": case "case": {
      if (live) {
        // The account's version of the customer's hosted page, written by their Claude; approved in Pages.
        if (!dry && !(s.asks ??= []).some((y) => y.nodeId === x.id && y.accountId === a.id && y.playId === p.id && (y.status === "writing" || y.status === "waiting")))
          s.asks.unshift({ id: `ak-${uid()}`, playId: p.id, nodeId: x.id, accountId: a.id, stepKey: key, kind: "page", uses: x.uses, status: "writing", at: iso(now) });
        cell("wait", "Your Claude is writing", "Approve it in Pages");
        return { out: `${a.name}'s version of your page is being written by your Claude · approve it in Pages`, credits: b.credits, wait: true };
      }
      if (!dry && x.tpl === "page" && !s.pages.some((pg) => pg.accountId === a.id)) s.pages.push({ id: `pg-${uid()}`, name: a.name, stage: p.stage, kind: "1:1", accountId: a.id, accounts: 1, status: "waiting", h1: `${a.name}: ${a.latest || "a page of its own"}`, sub: "Written by your Claude from the research", cta: "See it with your contracts", proof: "", uses: a.findings.slice(0, 2).map((f) => f.title), visits: 0, visitors: [] });
      cell("wait", "Waiting for you", "Written by your Claude");
      return { out: `${b.name} written by your Claude · waits for your yes`, credits: b.credits, wait: true };
    }
    case "post": case "brief": {
      // The customer's Claude writes it (live: the worker, on their plan; demo: a stand-in), a person approves.
      if (!dry && !(s.asks ??= []).some((y) => y.nodeId === x.id && y.accountId === a.id && y.playId === p.id && (y.status === "writing" || y.status === "waiting")))
        s.asks.unshift({ id: `ak-${uid()}`, playId: p.id, nodeId: x.id, accountId: a.id, stepKey: key, kind: x.tpl, uses: x.uses, status: live ? "writing" : "waiting", text: live ? undefined : demoAsk(x.tpl, a), at: iso(now) });
      cell("wait", live ? "Your Claude is writing" : "Waiting for the rep", `For ${a.owner === "–" ? "the rep" : a.owner}`);
      return { out: `${b.name} ${live ? "being written" : "written"} by your Claude · waits for ${a.owner === "–" ? "the rep" : a.owner}`, credits: b.credits, wait: true };
    }
    case "mail": case "invite": {
      // On the customer's own mail tool (a postcard or handwritten card to an address, or a gift by email).
      // Always waits for a yes.
      const m = mailPlan(s, a, x);
      if (m) {
        if (!dry && !(s.mail ??= []).some((y) => y.nodeId === x.id && y.accountId === a.id && y.playId === p.id && y.status === "waiting"))
          s.mail.unshift({ id: `ml-${uid()}`, playId: p.id, runId: "", nodeId: x.id, accountId: a.id, stepKey: key, ...m, status: "waiting", at: iso(now), test: s.setup.mailTools?.[m.via] === "test" });
        cell("wait", "Waiting for you", `${MAIL_KIND[m.kind]} to ${m.to.name}`);
        return { out: `${m.kind === "gift" ? `${m.gift?.name ?? "A gift"} by email` : m.kind === "card" ? "A handwritten card" : "A postcard"} to ${m.to.name}${m.to.title ? ` (${m.to.title})` : ""} · waits for your yes`, credits: 0, wait: true };
      }
      const text = x.tpl === "mail" ? `Mail to ${a.name}` : `Event invite for ${a.name}`;
      if (!dry) (s.tasks ??= []).push({ id: `t-${uid()}`, text, owner: a.owner === "–" ? (s.plan.lead || "You") : a.owner, due: iso(now + 3 * DAY), week: "this", accountId: a.id, note: `From “${p.name}” · ${!anyMailTool(s.setup.mailTools) ? "connect Lob or Goody in Settings › Connections to send it from the play" : "no one in the buying group to send it to yet"}` });
      cell("ok", "Task made", `For ${a.owner === "–" ? "you" : a.owner}`);
      return { out: `${text}: a task for ${a.owner === "–" ? "you" : a.owner}, due in 3 days`, credits: 0 };
    }
    case "email": {
      // One email per person in the chosen buying roles, written by the customer's Claude, approved by a person, then
      // added to the customer's Instantly campaign. Nobody gets two from plays within 7 days.
      const roles = x.email?.roles?.length ? x.email.roles : ["Champion"];
      const recentTo = new Set((s.asks ?? []).filter((y) => y.kind === "email" && now - ms(y.at) < 7 * DAY && y.status !== "skipped").map((y) => y.to?.personId));
      // Signal plays: to the people behind the signal (who engaged), citing it.
      const bySignal = x.email?.who === "signal";
      const sig = (a.signals ?? []).filter((y) => !y.ignored && y.tag && y.personId && now - ms(y.at) < 30 * DAY);
      const who = bySignal ? a.people.filter((y) => y.email && sig.some((z) => z.personId === y.id) && !recentTo.has(y.id)) : a.people.filter((y) => y.email && y.role && roles.includes(y.role) && !recentTo.has(y.id));
      const usesFor = (personId: string) => (bySignal ? [...(x.uses ?? []), ...sig.filter((z) => z.personId === personId).slice(0, 2).map((z) => z.what)] : x.uses);
      if (!who.length) { const none = bySignal ? "no one behind the signal with an email" : `no ${roles.join(" or ").toLowerCase()} with an email`; cell("off", "No one to email", none[0]!.toUpperCase() + none.slice(1)); return { out: `Skipped: ${none}${recentTo.size ? " (or emailed in the last 7 days)" : ""}`, credits: 0, skip: "no one" }; }
      if (!dry) for (const y of who) (s.asks ??= []).unshift({ id: `ak-${uid()}`, playId: p.id, nodeId: x.id, accountId: a.id, stepKey: key, kind: "email", uses: usesFor(y.id),
        to: { personId: y.id, name: y.name, email: y.email!, title: y.title, role: y.role }, status: live ? "writing" : "waiting", ...(live ? {} : demoEmail(a, y.name, x.email?.angle)), at: iso(now) });
      cell("wait", live ? "Your Claude is writing" : "Waiting for you", `${who.length} email${who.length === 1 ? "" : "s"} to review`);
      return { out: `${who.length} email${who.length === 1 ? "" : "s"} (${who.map((y) => y.name).join(", ")}) ${live ? "being written" : "written"} by your Claude · wait for your yes`, credits: who.length, wait: true };
    }
    case "linkedin": {
      const who = a.people.filter((y) => y.role).slice(0, 3);
      if (!dry) for (const y of who) (s.tasks ??= []).push({ id: `t-${uid()}`, text: `${x.task === "message" ? "Message" : "Connect with"} ${y.name} (${y.title}) on LinkedIn`, owner: a.owner === "–" ? (s.plan.lead || "You") : a.owner, due: iso(now + 2 * DAY), week: "this", accountId: a.id, note: `${a.name} · from “${p.name}”${y.linkedin ? ` · ${y.linkedin}` : ""}` });
      cell(who.length ? "ok" : "off", who.length ? `${who.length} tasks` : "No one yet", `For ${a.owner === "–" ? "you" : a.owner}`);
      return { out: who.length ? `${who.length} LinkedIn task${who.length === 1 ? "" : "s"} for ${a.owner === "–" ? "you" : a.owner}: ${x.task === "message" ? "message" : "connect with"} ${who.map((y) => y.name).join(", ")}` : "Skipped: no one in the buying group yet", credits: 0, skip: who.length ? undefined : "no one" };
    }
    case "crm": {
      const nx = x.crm?.text?.trim() || `${p.name}: ${a.latest || STAGE_LABEL[a.stage]}`;
      if (!dry) a.next = { who: x.crm?.who ?? "sales", text: nx };
      cell("ok", "Updated", s.setup.connected.hubspot ? "HubSpot card" : "On the account");
      return { out: `Next step: “${nx}”${s.setup.connected.hubspot ? " · on the account's HubSpot card at the next sync" : " · saved on the account (HubSpot isn't connected)"}`, credits: 0 };
    }
    case "program": {
      if (!dry) { a.priority = "1:1"; (s.tasks ??= []).push({ id: `t-${uid()}`, text: `Plan the 1:1 program for ${a.name}`, owner: s.plan.lead || "You", due: iso(now + 2 * DAY), week: "this", accountId: a.id, note: `From “${p.name}” · its own page, ads and a weekly check` }); }
      cell("ok", "1:1", "Its own page, ads and weekly check");
      return { out: `${a.name} moved to 1:1: plays for 1:1 accounts pick it up, and a task to plan its program`, credits: 0 };
    }
    case "tell": {
      if (!dry) (s.tells ??= []).unshift({ id: `tl-${uid()}`, accountId: a.id, owner: a.owner, at: iso(now), text: `${a.name}: ${a.latest || `now in ${STAGE_LABEL[a.stage]}`} · from “${p.name}”${a.next?.text ? ` · next: ${a.next.text}` : ""}`, sent: live ? undefined : iso(now) });
      if (!dry) a.notes.unshift({ id: `${a.id}-n${uid()}`, at: iso(now), by: "Agent", kind: "agent", text: `“${p.name}”: told ${a.owner === "–" ? "the team" : a.owner} · ${a.latest || STAGE_LABEL[a.stage]}` });
      cell("ok", "Sent", s.setup.connected.slack ? "Slack and email" : "Email");
      return { out: `Told ${a.owner === "–" ? "the team" : a.owner} by ${s.setup.connected.slack ? "Slack and email" : "email"}`, credits: 0 };
    }
    default: cell("ok", "Done"); return { out: "Done", credits: b.credits };
  }
}

/** Which of the customer's own tools sends each kind: a postcard on Lob, else PostGrid, else Thanks.io; a handwritten
 * card on Thanks.io; a gift on Goody, else Snappy. Null = nothing connected for it.
 */
export function mailVia(t: AbmFlow["setup"]["mailTools"], kind: MailItem["kind"]): MailVia | null {
  t ??= {};
  if (kind === "gift") return t.goody ? "goody" : t.snappy ? "snappy" : null;
  if (kind === "card") return t.thanks ? "thanks" : null;
  return t.lob ? "lob" : t.postgrid ? "postgrid" : t.thanks ? "thanks" : null;
}
export const anyMailTool = (t: AbmFlow["setup"]["mailTools"]) => !!t && Object.values(t).some(Boolean);

/** Who gets the mail and how: the block's buying role (else the champion, else anyone); a gift needs an email (they
 * type their own address); a postcard or card has its address typed at approval. Null = no tool or no one.
 */
export function mailPlan(s: AbmFlow, a: Account, x: GNode): Pick<MailItem, "to" | "via" | "kind" | "message" | "gift"> | null {
  const t = s.setup.mailTools;
  const cfg = x.mail ?? { kind: x.tpl === "invite" ? "postcard" as const : mailVia(t, "gift") ? "gift" as const : "postcard" as const, message: x.tpl === "invite" ? "{first_name}, we'd like you at our roundtable for {company}'s peers. Details on the back." : "{first_name}, a small thank-you from us." };
  // The kind asked for when its tool is connected, else a postcard, else a gift.
  const kind = ([cfg.kind, "postcard", "gift"] as const).find((k) => mailVia(t, k));
  if (!kind) return null;
  const via = mailVia(t, kind)!;
  const people = a.people.filter((y) => kind !== "gift" || y.email);
  const who = people.find((y) => y.role === (cfg.role ?? "Champion")) ?? people.find((y) => y.role === "Champion") ?? people[0];
  if (!who) return null;
  const first = who.name.split(" ")[0] ?? who.name;
  return { to: { name: who.name, title: who.title, email: who.email, company: a.name }, via, kind, message: cfg.message.replace(/\{first_name\}/g, first).replace(/\{company\}/g, a.name), gift: kind === "gift" ? cfg.gift ?? { id: "", name: "Gift of choice" } : undefined };
}

/** The demo's stand-in for the customer's Claude writing an email (live: their own Claude, pipeline/abm-flow/blocks.ts). */
function demoEmail(a: Account, name: string, angle?: string): { subject: string; text: string } {
  const first = name.split(" ")[0] ?? name; const f = a.findings.find((x) => !/^Research check from|^Found |^No one found/.test(x.title))?.title;
  return { subject: `${a.name} and renewals`, text: `${first},\n\n${f ? `Saw that ${f.charAt(0).toLowerCase()}${f.slice(1)}. ` : ""}${angle?.trim() || "Teams your size usually find renewals in three places: inboxes, a spreadsheet and someone's memory."} We put every contract in one list with a reminder 90 days out.\n\nWorth a look for ${a.name}?` };
}

/** The demo's stand-in for the customer's Claude: short, from what's on the account. */
function demoAsk(kind: "post" | "brief", a: Account): string {
  const f = a.findings.find((x) => !/^Research check from|^Found |^No one found/.test(x.title))?.title ?? a.latest ?? "";
  return kind === "brief"
    ? `${a.name}, now in ${STAGE_LABEL[a.stage]}.\nWhy now: ${f || "they're engaging this week"}.\nWho: ${a.people.slice(0, 3).map((x) => `${x.name} (${x.title})`).join(", ") || "the buying group is still being found"}.\nOpen with: what changed for them, then one line on how teams like theirs handle it.`
    : `Teams like ${a.name}'s keep running into the same thing: ${f ? f.toLowerCase() : "renewals that sneak up on them"}. Here's what we see working: one list, an owner for each contract, and a reminder 90 days out. Happy to share the checklist.`;
}

/** Has what a Wait until block waits for happened since it started? */
function waitMet(a: Account, x: GNode, from: number, now: number): string | null {
  const sig = (a.signals ?? []).filter((y) => ms(y.at) >= from);
  if (x.until === "visit" && sig.some((y) => ["pricing", "strong", "content", "other"].includes(y.kind))) return "Someone visited the site";
  if (x.until === "reply" && sig.some((y) => y.kind === "demo")) return "Someone replied";
  if (x.until === "click" && sig.some((y) => y.kind === "ad")) return "An ad click";
  if (now - from >= (x.days ?? (x.until === "days" ? 2 : 7)) * DAY) return `${x.days ?? (x.until === "days" ? 2 : 7)} days passed`;
  return null;
}

/** Move one run as far as it can go now. `dry` (tests) changes nothing outside the run and skips waits and approvals. */
export function advance(s: AbmFlow, p: Play, g: Graph, r: PlayRun, now: number, live = false, dry = false): boolean {
  const keys = stepKeys(g); let moved = false; let guard = 0;
  const a = s.accounts.find((x) => x.id === r.accountId);
  const stop = dry ? null : stopWhy(s, p, a, r);
  if (stop && r.status !== "done") { r.status = "stopped"; r.note = stop; r.queue = []; r.updated = iso(now); return true; }
  if (!a) return false;
  const next = (id: string, label?: "yes" | "no") => { for (const e of g.edges.filter((y) => y.from === id && (!label || y.label === label))) if (!r.seen.includes(e.to) && !r.queue.includes(e.to)) r.queue.push(e.to); };
  const log = (x: GNode, out: string, o: Partial<RunStep> = {}) => { r.steps.push({ node: x.id, label: nodeLabel(x), at: iso(now), out, ok: true, ...o }); r.path.push(nodeLabel(x)); };
  const blocked: string[] = [];
  while (r.queue.length && guard++ < 60) {
    const id = r.queue.shift()!; const x = g.nodes.find((y) => y.id === id);
    if (!x) continue;
    if (x.kind === "start") { r.seen.push(id); next(id); moved = true; continue; }
    if (x.kind === "stop") { r.seen.push(id); log(x, "Stopped here"); moved = true; continue; }
    if (x.kind === "if") {
      const yes = meets(s.rules!, s, a, x.cond ?? "roles", x.n);
      r.seen.push(id); log(x, yes ? "Yes" : "No", { why: `${condText(x)}: ${yes ? "met" : "not met"}` }); next(id, yes ? "yes" : "no"); moved = true; continue;
    }
    if (x.kind === "wait") {
      if (!dry) { r.waitFrom ??= iso(now); const met = waitMet(a, x, ms(r.waitFrom), now); if (!met) { blocked.push(id); continue; } r.waitFrom = undefined; r.seen.push(id); log(x, met); }
      else { r.seen.push(id); log(x, "Skipped in a test"); }
      next(id); moved = true; continue;
    }
    // Do
    const key = keys[id] ?? x.tpl ?? id; const b = BLOCK[x.tpl ?? ""];
    if (b?.yes && r.steps.some((st) => st.node === id)) {
      // Already asked: move on once the person said yes (the cell turned ok, or the page went live).
      const c = p.cells[a.id]?.[key]; const pageLive = x.tpl === "page" && s.pages.some((pg) => pg.accountId === a.id && pg.status === "live");
      const ml = (s.mail ?? []).find((y) => y.nodeId === id && y.accountId === a.id && y.playId === p.id && ms(y.at) >= ms(r.started));
      if (ml && !ml.runId) ml.runId = r.id;
      const aks = (s.asks ?? []).filter((y) => y.nodeId === id && y.accountId === a.id && y.playId === p.id && ms(y.at) >= ms(r.started));
      if (x.tpl === "email" && aks.length) {
        if (aks.some((y) => y.status === "writing" || y.status === "waiting")) { blocked.push(id); continue; }
        const okN = aks.filter((y) => y.status === "approved").length;
        r.seen.push(id); r.steps.push({ node: id, label: "Email approved", at: iso(now), out: `${okN} approved${aks.length - okN ? `, ${aks.length - okN} not sent` : ""} · they go out through your sender`, ok: true }); next(id); moved = true; continue;
      }
      const ak = aks[0];
      if (ak?.status === "skipped") { r.seen.push(id); r.steps.push({ node: id, label: `${b.name} not used`, at: iso(now), out: ak.note ?? "Skipped", ok: true }); next(id); moved = true; continue; }
      if (ak?.status === "approved") { r.seen.push(id); r.steps.push({ node: id, label: `${b.name} approved`, at: iso(now), out: ak.kind === "brief" ? "Sent to the rep" : ak.kind === "page" ? `Live for ${a.name}${ak.link ? ` · ${ak.link}` : ""}` : "Ready for the rep to share", ok: true }); next(id); moved = true; continue; }
      if (ml?.status === "skipped") { r.seen.push(id); r.steps.push({ node: id, label: `${b.name} not sent`, at: iso(now), out: ml.note ?? "Skipped by you", ok: true }); next(id); moved = true; continue; }
      if (dry || c?.state === "ok" || pageLive || (ml && ml.status !== "waiting")) { r.seen.push(id); r.steps.push({ node: id, label: `${b.name} approved`, at: iso(now), out: "Approved", ok: true }); next(id); moved = true; continue; }
      blocked.push(id); continue;
    }
    const res = doBlock(s, p, a, x, key, now, live, dry);
    log(x, res.out, { credits: res.credits || undefined, why: res.skip ? `Skipped: ${res.skip}` : undefined });
    if (res.wait && !dry) { blocked.push(id); moved = true; continue; }
    r.seen.push(id); next(id); moved = true;
  }
  r.queue = [...blocked, ...r.queue];
  const waitsYes = blocked.some((id) => g.nodes.find((y) => y.id === id)?.kind === "do");
  const status: RunStatus = r.queue.length ? (waitsYes ? "yes" : "waiting") : "done";
  if (status !== r.status) { r.status = status; moved = true; }
  if (moved) r.updated = iso(now);
  return moved;
}

const newRun = (p: Play, a: Account, now: number, by: PlayRun["by"]): PlayRun => {
  const st = startOf(p.graph!)!;
  return { id: `run-${uid()}`, accountId: a.id, version: p.version ?? 1, status: "running", queue: [st.id], seen: [], path: [], steps: [], started: iso(now), updated: iso(now), by };
};
/** Accounts the play's triggers bring in now that don't already have a run (or ran within the re-entry wait). */
export function entering(s: AbmFlow, p: Play & RunState, now: number): Account[] {
  if (!p.graph) return [];
  const st = startOf(p.graph)?.start; const reentry = (st?.leaveDays ?? 45) * DAY;
  const runs = p.runs ?? [];
  return inPlay(s, p, p.graph).filter((a) => !(p.skip ?? []).includes(a.id) && !a.deal
    && !runs.some((r) => r.accountId === a.id && (["running", "yes", "waiting"].includes(r.status) || now - ms(r.started) < reentry)));
}
const SCHED_DAYS: Record<string, number[]> = { "Every Monday": [1], "Every Tue + Thu": [2, 4], "First of the month": [] };
function scheduleDue(p: Play & RunState, sched: string, now: number): boolean {
  const d = new Date(now); const today = d.toISOString().slice(0, 10);
  if ((p.schedAt ?? "").slice(0, 10) === today || d.getHours() < 7) return false;
  return sched === "First of the month" ? d.getDate() === 1 : (SCHED_DAYS[sched] ?? []).includes(d.getDay());
}

/** One tick for every live play: start runs for accounts the triggers bring in, then move every open run on. */
export function runTick(s: AbmFlow, now = Date.now(), live = false): boolean {
  let changed = false;
  for (const p0 of s.plays) {
    const p = p0 as Play & RunState;
    if (!p.on || !p.graph || !p.version || !startOf(p.graph)) continue;
    p.runs ??= [];
    // Accounts that stopped matching come off the "not now" list, so entering again starts a run.
    if (p.skip?.length) { const inNow = new Set(inPlay(s, p, p.graph).map((a) => a.id)); const keep = p.skip.filter((id) => inNow.has(id)); if (keep.length !== p.skip.length) { p.skip = keep; changed = true; } }
    const sched = startOf(p.graph)?.start?.schedule;
    const go = sched ? scheduleDue(p, sched, now) : true;
    if (go) {
      const xs = entering(s, p, now).filter((a) => !a.paused);   // a paused account starts nothing new
      for (const a of xs) { p.runs.unshift(newRun(p, a, now, sched ? "schedule" : "trigger")); changed = true; }
      if (sched) { p.schedAt = iso(now); changed = true; }
    }
    for (const r of p.runs) {
      if (!["running", "yes", "waiting"].includes(r.status)) continue;
      // A run stays on the version it started with; a newer publish only changes new runs.
      const g = r.version === p.version ? p.graph : (p as any).graphs?.[r.version] ?? p.graph;
      if (advance(s, p, g, r, now, live)) changed = true;
    }
    if (p.runs.length > MAX_RUNS) { p.runs = p.runs.slice(0, MAX_RUNS); changed = true; }
  }
  return changed;
}

/** Publish: the triggers go live; "Run on the N here now" starts runs for accounts already in, else they wait to re-enter. */
export function goLive(s: AbmFlow, p: Play & RunState, runExisting: boolean, now = Date.now()) {
  p.on = true; p.liveAt = iso(now); p.runs ??= [];
  const xs = entering(s, { ...p, skip: [] }, now);
  if (runExisting) { for (const a of xs) p.runs.unshift(newRun(p, a, now, "publish")); p.skip = []; }
  else p.skip = xs.map((a) => a.id);
}
/** Run by hand on chosen accounts. */
export function runOn(s: AbmFlow, p: Play & RunState, ids: string[], now = Date.now()) {
  p.runs ??= [];
  for (const id of ids) { const a = s.accounts.find((x) => x.id === id); if (a && !p.runs.some((r) => r.accountId === id && ["running", "yes", "waiting"].includes(r.status))) p.runs.unshift(newRun(p, a, now, "hand")); }
}

// ---- tests: nothing changes outside the copy ------------------------------------------------------------------------------
export type TestPath = { account: string; accountId: string; path: string[]; credits: number; ends: string };
/** Walk the whole play for up to 3 accounts, waits skipped and approvals assumed. */
export function testPath(s: AbmFlow, p: Play, g: Graph, n = 3, now = Date.now()): TestPath[] {
  const copy = structuredClone(s); const pc = copy.plays.find((x) => x.id === p.id)!; const st = startOf(g); if (!st) return [];
  return inPlay(copy, pc, g).slice(0, n).map((a) => {
    const r: PlayRun = { id: "test", accountId: a.id, version: 0, status: "running", queue: [st.id], seen: [], path: [], steps: [], started: iso(now), updated: iso(now) };
    advance(copy, pc, g, r, now, false, true);
    return { account: a.name, accountId: a.id, path: r.path, credits: r.steps.reduce((t, x) => t + (x.credits ?? 0), 0), ends: r.queue.length ? "Waits" : "Done" };
  });
}
/** Try one block on one account: what it would do and what it costs. */
export function testBlock(s: AbmFlow, p: Play, g: Graph, nodeId: string, accountId: string, now = Date.now()): RunStep | null {
  const copy = structuredClone(s); const pc = copy.plays.find((x) => x.id === p.id)!; const x = g.nodes.find((y) => y.id === nodeId); const a = copy.accounts.find((y) => y.id === accountId);
  if (!x || !a) return null;
  if (x.kind === "if") { const yes = meets(copy.rules!, copy, a, x.cond ?? "roles", x.n); return { node: x.id, label: nodeLabel(x), at: iso(now), out: yes ? "Yes" : "No", why: `${condText(x)}: ${yes ? "met" : "not met"}`, ok: true }; }
  if (x.kind !== "do") return { node: x.id, label: nodeLabel(x), at: iso(now), out: "Nothing to test", ok: true };
  const res = doBlock(copy, pc, a, x, stepKeys(g)[x.id] ?? x.tpl ?? x.id, now, false, true);
  return { node: x.id, label: nodeLabel(x), at: iso(now), out: res.out.replace(/ · waits for.*$/, " · would wait for a yes"), credits: res.credits || undefined, ok: true };
}
export const openRuns = (p: Play) => ((p as Play & RunState).runs ?? []).filter((r) => ["running", "yes", "waiting"].includes(r.status));
export const stageOf = (p: Play): Stage => p.stage;
