"use client";
import { everyVisible } from "@/lib/poll";
// The ABM agent's store: one state, read with useSyncExternalStore. Demo keeps it in localStorage under its own key
// and seeds 24 accounts; live loads and saves it on the server (/api/abm/flow). Every action is here, not in the
// screens.
import { useEffect, useSyncExternalStore } from "react";
import { act } from "./store";
import { isLive } from "./mode";
import {
  DAY, DEMO_FINDS, DIGEST, quarterNow, ROLES, TAG_RULES, demoFlow, emptyFlow, newFindings, uid, STAGE_LABEL, startAccount, zeroFlow, fitWord, MAIL_KIND, missingRoles,
  type AbmFlow, type Account, type BStep, type Campaign, type HandoffSet, type Limits, type Member, type Person, type Play, type Priority, type Role, type Schedule, type Stage, type Task, type TagRules, type Digest, type AccountAds,
  removeAccountsFrom, restoreAccountsTo, pauseAccountIn,
} from "./abm-flow";
import type { LiSetup } from "./li-spec";
import { DEFAULT_RULES, demoSignals, evaluate, type Rules } from "./abm-engine";
import { PLAY_TEMPLATES, doOrder, graphFromFlow, graphFromTemplate, groupDraft, problems, type Graph } from "./abm-graph";
import { goLive, runOn, runTick, stepKeys, testPath, type RunState, type TestPath } from "./abm-run";

// The engine's data on every workspace: rules, each account's signals and priority.
const PRIO: Record<string, Priority> = { meadowstudio: "1:1", ridgesystems: "1:1", pebblestudio: "1:1", halologistics: "1:1", glowlabs: "1:few", novahealth: "1:few", birchsystems: "1:few", tidehealth: "1:few", saltworks: "1:few", juniperstudio: "1:few" };
function withEngine(f: AbmFlow): AbmFlow {
  f.rules ??= structuredClone(DEFAULT_RULES);
  f.ruleVersions ??= [{ ...structuredClone(DEFAULT_RULES), version: 2, salesScore: 60, note: "hand-off at score 60" }, { ...structuredClone(DEFAULT_RULES), version: 1, note: "first rules" }];
  // Live: real accounts start with no signals; only the demo gets made-up ones.
  const demo = !isLive() && f.plan.quarter === "Q4";
  for (const a of f.accounts) { a.signals ??= demo ? demoSignals(a) : []; a.priority ??= PRIO[a.id] ?? "1:many"; a.comments ??= []; }
  // Weekly tasks, hand-off settings, contact limits, team, play timelines, a job change.
  f.tasks ??= demo && f.accounts.length ? [
    { id: "t1", text: "Call Birch Systems", owner: "Dana O.", due: "Fri", note: "Not done · still no meeting", week: "last", accountId: "birchsystems" },
    { id: "t2", text: "Change the ad for Juniper Studio", owner: "Ana R.", due: "Thu", done: true, note: "New page drafted instead", week: "last", accountId: "juniperstudio" },
    { id: "t3", text: "Find an economic buyer at Glow Labs", owner: "Agent", due: "Mon", note: "Searching: 2 candidates", week: "last", accountId: "glowlabs" },
  ] : [];
  f.handoffSet ??= { check: true, holdHours: 2, remindDays: 1, escalateDays: 2, repCap: f.plan.goal.perRep || 10, reasons: [
    { text: "Already talking to them", then: "Marketing keeps warming" }, { text: "Bad timing: budget or freeze", then: "Back in 30 days" },
    { text: "Wrong person or wrong company", then: "To the weekly review" }, { text: "Not a fit after all", then: "To the weekly review" }, { text: "Other (write why)", then: "Marketing keeps warming" }] };
  f.limits ??= { adsPerWeek: 3, postsPerWeek: 1, mailPerMonth: 1, outboundOwner: true, outboundWaitDays: 30, quietFrom: "Dec 20", quietTo: "Jan 3" };
  f.team ??= isLive() ? (f.plan.lead ? [{ id: "m1", name: f.plan.lead, title: "Marketing", role: "Admin" }] : []) : [
    { id: "m1", name: f.plan.lead, title: "Head of Marketing", role: "Admin" }, { id: "m2", name: f.plan.salesLead, title: "VP Sales", role: "Sales manager" },
    ...f.plan.reps.map((r, i) => ({ id: `m${3 + i}`, name: r, title: "Account Executive", role: "Rep" as const })), { id: "m9", name: "Jo T.", title: "Marketing Manager", role: "Marketing" as const }];
  for (const pl of f.plays) { pl.version ??= 3; pl.flow ??= flowFromSteps(pl); pl.graph ??= graphFromFlow(pl, pl.flow); if (demo && pl.id === "group" && pl.gdraft === undefined && pl.version === 3) pl.gdraft = groupDraft(); }
  if (demo) for (const a of f.accounts) if (a.ads === undefined) { const ad = demoAds(f, a); if (ad) { a.ads = ad; a.signals = [...(a.signals ?? []), ...ad.days.filter((x) => x.seen).map((x, i) => ({ id: `${a.id}-seen${i}`, at: `${x.d}T09:00:00.000Z`, kind: "seen" as const, what: `Saw ads ${x.seen} times`, source: "ads" as const, who: `${a.name} · by company`, role: "none" as const }))]; } }
  if (demo) for (const a of f.accounts) for (const p of a.people) if (p.id === "ms-lena" && !p.joined) p.joined = { at: new Date(Date.now() - 21 * 864e5).toISOString(), from: "Brightline", usedUs: true };
  return f;
}

/** The live campaign an account is in: its own 1:1, or its stage's (and industry's) campaign. */
export const campaignFor = (f: AbmFlow, a: Account) => f.campaigns.find((c) => c.accountId === a.id) ?? f.campaigns.find((c) => !c.accountId && c.stage === a.stage && (!c.industry || c.industry === a.industry));
// Demo: LinkedIn's per-company results for accounts in a live campaign. Ad days every 2–4 days for 30 days; the
// clicks are the account's own ad-click signals, so the card, the Journey and the score agree.
function demoAds(f: AbmFlow, a: Account): AccountAds | undefined {
  const c = campaignFor(f, a); if (!c || c.status !== "live") return undefined;
  let h = 0; for (const ch of a.id) h = (h * 31 + ch.charCodeAt(0)) >>> 0; const rnd = () => ((h = (h * 1103515245 + 12345) >>> 0) % 1000) / 1000;
  const day = (n: number) => new Date(Date.now() - n * 864e5).toISOString().slice(0, 10);
  const clicks = new Map<string, number>(); for (const s of a.signals ?? []) if (s.kind === "ad") clicks.set(s.at.slice(0, 10), (clicks.get(s.at.slice(0, 10)) ?? 0) + 1);
  const days: AccountAds["days"] = [];
  for (let n = 1 + Math.floor(rnd() * 2); n <= 30; n += 2 + Math.floor(rnd() * 3)) days.push({ d: day(n), seen: 8 + Math.floor(rnd() * (c.accountId ? 60 : 30)), clicks: clicks.get(day(n)) ?? 0 });
  for (const [d, k] of clicks) if (!days.some((x) => x.d === d) && Date.now() - new Date(d).getTime() < 30 * 864e5) days.push({ d, seen: 5 + k * 6, clicks: k });
  days.sort((x, y) => y.d.localeCompare(x.d));
  const impressions = days.reduce((n, x) => n + x.seen, 0), k = days.reduce((n, x) => n + x.clicks, 0);
  const at = new Date(); at.setHours(6, 30, 0, 0);
  return { campaignId: c.id, at: at.toISOString(), impressions, clicks: k, spend: Math.round(impressions * 0.035 + k * 1.2), days };
}

// ---- play timelines ----
export const TPL: Record<string, { name: string; text: string; who: BStep["who"]; approval?: string; kind: "data" | "ai" | "to"; sub: string }> = {
  people: { name: "Find people", text: "Find people for the missing roles", who: "Agent", kind: "data", sub: "Buying roles" },
  research: { name: "Research", text: "Research check", who: "Agent", kind: "ai", sub: "On the plan’s schedule" },
  aud: { name: "Audience", text: "Add the buying group to the LinkedIn audience", who: "Agent", kind: "to", sub: "LinkedIn ads" },
  ads: { name: "Ads", text: "Run the stage’s LinkedIn ads", who: "Agent", kind: "to", sub: "LinkedIn" },
  page: { name: "Page", text: "Page for the account", who: "Your Claude", get approval() { return `${me()} approves`; }, kind: "ai", sub: "You approve" },
  case: { name: "Business case page", text: "Business case page", who: "Your Claude", get approval() { return `${me()} approves`; }, kind: "ai", sub: "You approve" },
  post: { name: "Rep post", text: "Post for the rep to share", who: "Your Claude", approval: "The rep approves", kind: "ai", sub: "The rep approves" },
  mail: { name: "Mail", text: "Mail a useful resource", who: "Agent", kind: "to", sub: "Direct mail" },
  invite: { name: "Event invite", text: "Roundtable invite", who: "The rep", kind: "to", sub: "Ads + rep" },
  brief: { name: "Brief for the rep", text: "Brief for the rep", who: "Your Claude", kind: "ai", sub: "To the owner" },
  tell: { name: "Tell the rep", text: "Tell the rep in Slack", who: "Agent", kind: "to", sub: "Slack" },
  // The older account plays' steps on the canvas.
  email: { name: "Email", text: "Email the buying group", who: "Your Claude", get approval() { return `${me()} approves`; }, kind: "ai", sub: "You approve" },
  linkedin: { name: "LinkedIn task", text: "Connect on LinkedIn", who: "The rep", kind: "to", sub: "A task for the owner" },
  crm: { name: "Update HubSpot", text: "Next step on the HubSpot card", who: "Agent", kind: "to", sub: "HubSpot" },
  program: { name: "1:1 program", text: "Move to 1:1", who: "Agent", kind: "to", sub: "1:1" },
};
function flowFromSteps(pl: Play): BStep[] {
  return [{ id: "when", kind: "when", text: `An account enters ${STAGE_LABEL[pl.stage]}` },
    ...pl.steps.map((s): BStep => { const t = TPL[s.key]; return { id: s.key, kind: "do", tpl: s.key, text: s.key === "research" ? `Research check · ${s.sub}` : s.key === "ads" ? `${s.name} on LinkedIn` : t?.text ?? s.name, who: t?.who ?? "Agent", approval: t?.approval, only: "all" }; }),
    ...(pl.stage === "aware" || pl.stage === "interested" ? [{ id: "after", kind: "after" as const, text: "30 days without moving → weekly review as stuck", days: 30 }] : [])];
}

const KEY = "gtm-abm-flow-v1";
let state: AbmFlow = emptyFlow();
let loaded = false;
const listeners = new Set<() => void>();
const notify = () => listeners.forEach((l) => l());
const emit = () => { notify(); if (!loaded) return; if (isLive()) { if (live.ready) live.schedule(); return; } try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* private window */ } };
// Live: the company's ABM lives on the server (/api/abm/flow). Changes save 0.8 s after the last one, with the
// version they started from; if someone (or the worker: HubSpot, Slack) saved in between, the screen reloads theirs.
// Every minute, while nothing is waiting to save, it picks up what the worker changed.
const live = {
  ready: false, error: false, version: 0, timer: null as ReturnType<typeof setTimeout> | null, saving: false, failed: 0,
  schedule() { if (live.timer) clearTimeout(live.timer); live.timer = setTimeout(() => { live.timer = null; void live.save(); }, 800); },
  async pull(force = false) {
    if (!force && (live.timer || live.saving)) return;
    const r = await fetch("/api/abm/flow", { cache: "no-store", signal: AbortSignal.timeout(20_000) }).catch(() => null);
    if (!r?.ok) { if (!live.ready) live.error = true; return; }
    live.error = false;
    const j = await r.json() as { doc: AbmFlow; version: number };
    if (!force && j.version === live.version) return;
    live.version = j.version; state = withEngine(j.doc); notify();
    // Accounts a chat added since: onto the list each time it's read again.
    if (live.ready) void live.absorb();
  },
  /** Accounts added outside these screens (the chat's abm_add_accounts, the older ABM table: /api/abm/accounts) join
   *  the list the screens read, once (the chat added 10 accounts and ABM › Accounts said "ABM isn't set
   *  up yet"). One the person took off the list stays off. */
  absorbing: null as Promise<void> | null,
  /** One absorb at a time (two at once would add the same account twice). */
  absorb(): Promise<void> {
    if (!live.ready || live.error) return Promise.resolve();
    live.absorbing ??= live.absorbOnce().finally(() => { live.absorbing = null; });
    return live.absorbing;
  },
  async absorbOnce() {
    const r = await fetch("/api/abm/accounts", { cache: "no-store" }).catch(() => null);
    if (!r?.ok) return;
    const j = await r.json().catch(() => null) as { accounts?: { name?: string; domain?: string; tier?: number }[] } | null;
    const known = new Set([...state.accounts, ...(state.removedAccounts ?? [])].map((a) => a.domain.toLowerCase()));
    const fresh = (j?.accounts ?? []).filter((a) => a.domain && !known.has(a.domain.toLowerCase()));
    if (!fresh.length) return;
    set((p) => {
      const start = p.accounts.length; const lv = { by: "You", quarter: p.plan.quarter || quarterNow().quarter };
      p.accounts.push(...fresh.map((a, i) => {
        const x = startAccount({ name: a.name || a.domain!, domain: a.domain!.toLowerCase(), starts: "target", owner: "–", why: "Added in a chat" }, start + i, lv);
        // The tier asked for in the chat; nobody has said sales agreed.
        const tier = ({ 1: "1:1", 2: "1:few", 3: "1:many" } as const)[a.tier as 1 | 2 | 3]; if (tier) x.priority = tier;
        x.history[0] = { ...x.history[0]!, why: "Added in a chat" };
        return x;
      }));
    });
  },
  async save() {
    live.saving = true;
    try {
      const r = await fetch("/api/abm/flow", { method: "PUT", headers: { "content-type": "application/json" }, body: JSON.stringify({ doc: state, version: live.version }) });
      if (r.ok) { live.version = (await r.json()).version; live.failed = 0; }
      else if (r.status === 409) { live.saving = false; await live.pull(true); toast("Updated with changes made elsewhere"); }
      // A play change only our team makes: put it back and say why.
      else if (r.status === 403) { const j = await r.json().catch(() => ({})); live.saving = false; await live.pull(true); toast(j.error ?? "You can't change that"); }
      else throw new Error(String(r.status));
    } catch { if (++live.failed <= 3) { toast("Couldn’t save · trying again"); setTimeout(() => live.schedule(), 5000 * live.failed); } else toast("Couldn’t save · check your connection and reload"); }
    finally { live.saving = false; }
  },
};
const set = (fn: (p: AbmFlow) => void) => { const next = structuredClone(state); fn(next); state = next; emit(); };
const subscribe = (l: () => void) => { listeners.add(l); return () => { listeners.delete(l); }; };
const serverSnap = emptyFlow();
let toastSink: ((t: string) => void) | null = null;
const toast = (t: string, href?: string) => (toastSink ? toastSink(t) : act.notify(t, href));
/** The new look's live panels (components/agent-abm/live-*.tsx, a signed-in company on a live build): the same store
 *  (the company's server copy, /api/abm/flow), its messages in the panel's toasts instead of the old shell's. */
export function useLiveAbmFlow(onToast?: (t: string) => void): AbmFlow {
  if (onToast) toastSink = onToast;
  return useAbmFlow();
}
/** Whether the company's ABM has come from the server yet (live panels show "Loading" until then). */
export const abmLiveReady = () => live.ready && !live.error;
/** The first read failed or took over 20 s: the panels say so with Try again, never "Loading" for ever. */
export const abmLiveFailed = () => live.ready && live.error;
export function retryAbm() { live.ready = false; live.error = false; notify(); void live.pull(true).finally(() => { live.ready = true; state = { ...state }; notify(); }); }
/** How a hand-off goes out: Slack when it is connected (live); never an email we do not send. */
const slackWord = () => (!isLive() || state.setup.connected.slack ? " · going out in Slack" : " · Slack not connected: tell them yourself");
/** Who's acting: the plan's lead (live: the person who set ABM up). */
export const me = () => state.plan.lead || "You";
const nowIso = () => new Date().toISOString();

/** An ABM screen opened: accounts a chat added join the list now, not at the next minute's read. */
export function absorbAbmAccounts(): Promise<void> { return isLive() ? live.absorb() : Promise.resolve(); }

export function useAbmFlow(): AbmFlow {
  const s = useSyncExternalStore(subscribe, () => state, () => serverSnap);
  useEffect(() => {
    if (loaded) return;
    loaded = true;
    if (isLive()) {
      state = withEngine(emptyFlow()); notify();
      void live.pull(true).finally(() => { live.ready = true; state = { ...state }; notify(); void live.absorb(); });
      everyVisible(() => void live.pull(), 60_000);
      return;
    }
    try {
      const raw = localStorage.getItem(KEY); const j = raw ? JSON.parse(raw) as AbmFlow : null;
      // A new browser starts at "Set up ABM"; the made-up company is behind "See a sample". Older saved demo state is
      // the sample.
      state = withEngine(j?.v === 1 && j.setup && j.pages ? { ...j, sample: j.sample ?? j.setup.done } : zeroFlow());
    } catch { state = withEngine(zeroFlow()); }
    emit();
    // Plays run: every few seconds, live plays start runs for accounts their triggers bring in and move open runs on.
    // Plays already on without a run state count as live from now, so accounts already in them don't restart.
    setInterval(() => { // local-only: demo plays engine, no network
      if (!state.setup.done || !state.plays.some((x) => x.on)) return;
      const next = structuredClone(state); let ch = false;
      for (const pl of next.plays as (Play & RunState)[]) if (pl.on && pl.graph && !pl.liveAt) { goLive(next, pl, false); ch = true; }
      if (runTick(next, Date.now(), isLive()) || ch) { state = next; emit(); }
    }, 3000);
  }, []);
  return s;
}
export const abmFlowSnapshot = () => state;
/** Demo: always. Live: once the company's ABM has come from the server (so nothing flashes "not set up" first). */
export const abmLoaded = () => !isLive() || live.ready;
export const accById = (s: AbmFlow, id: string) => s.accounts.find((a) => a.id === id);
const acc = (p: AbmFlow, id: string) => p.accounts.find((a) => a.id === id)!;
const STAGES_ORDER: Stage[] = ["target", "aware", "interested", "sales", "opportunity", "won"];

export const flow = {
  /** Save what's waiting now (before a server action reads the document), then pick up what the server changed. */
  async saveNow() { if (!isLive()) return; if (live.timer) { clearTimeout(live.timer); live.timer = null; } while (live.saving) await new Promise((r) => setTimeout(r, 100)); await live.save(); },
  async reload() { if (isLive()) await live.pull(true); },
  /** Pick up what the worker changed, unless something is waiting to save. */
  async refresh() { if (isLive()) await live.pull(); },
  /** Demo only: put the demo back as it started. */
  reset() { state = withEngine(isLive() ? emptyFlow() : demoFlow()); emit(); toast("Demo reset"); },
  /** Demo only: start from nothing and walk the five setup steps. */
  zero() { state = withEngine(zeroFlow()); emit(); },
  /** "See a sample": the made-up company, running, to look around; "Start my own" goes back to zero. */
  sample() { state = withEngine(demoFlow()); emit(); },

  // ---- setup ----
  setupStep(step: 1 | 2 | 3 | 4 | 5) { set((p) => { p.setup.step = step; }); },
  setDigest(patch: Partial<Digest>) { set((p) => { p.digest = { ...DIGEST, ...p.digest, ...patch }; }); toast("Saved"); },
  setTagRules(patch: Partial<TagRules>) { set((p) => { p.setup.tag = { ...TAG_RULES, ...p.setup.tag, ...patch }; }); toast("Saved"); },
  setMatchMin(v: number, by = me()) { this.draftRules({ matchMin: v }); this.applyRules(by); },
  setSigns(signs: string[]) { set((p) => { p.setup.signs = signs; }); },
  /** Which ICPs the plan covers; empty = every active ICP. */
  setPlanIcps(ids: string[]) { set((p) => { p.plan.icps = [...new Set(ids)]; }); },
  /** "Find companies that fit · about $X": the person saw the price and asked; the worker searches these ICPs. */
  async askFits(icps: string[]) { set((p) => { p.sync ??= { log: [] }; p.sync.fitsAsked = { at: nowIso(), icps }; p.sync.fitsErr = undefined; }); await this.saveNow(); },
  /** Setup › Goal: a plan not signed yet moves to the quarter it's really for (next one when under 6 weeks are left). */
  fixQuarter() { const n = quarterNow(); if ((isLive() && !live.ready) || state.setup.done || state.plan.signed.marketing || state.plan.quarter === n.quarter) return; set((p) => { Object.assign(p.plan, n); }); },
  setGoal(g: Partial<AbmFlow["plan"]["goal"]>) { set((p) => { Object.assign(p.plan.goal, g); }); },
  /** Setup › Find accounts: a company you type in, by its website; picked straight away. */
  addFind(site: string) {
    const d = site.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^www\./, "").replace(/[/?#:].*$/, "");
    if (!/^[a-z0-9.-]+\.[a-z]{2,}$/.test(d)) { toast("That isn’t a website · try acme.com"); return; }
    if (state.finds.some((f) => f.domain === d)) { toast("Already in the list"); return; }
    const n = d.split(".")[0]!; const id = `f-${uid()}`;
    set((p) => { p.finds.unshift({ id, name: n.charAt(0).toUpperCase() + n.slice(1), domain: d, employees: 0, industry: "", fit: 0.8, why: "Added by you", signal: "–", tab: "fit" }); p.setup.picked = [...p.setup.picked, id]; });
  },
  togglePick(id: string) { set((p) => { const s = p.setup.picked; p.setup.picked = s.includes(id) ? s.filter((x) => x !== id) : [...s, id]; }); },
  pickAll(ids: string[], on: boolean) { set((p) => { p.setup.picked = on ? [...new Set([...p.setup.picked, ...ids])] : p.setup.picked.filter((x) => !ids.includes(x)); }); },
  propose() {
    set((p) => {
      const reps = p.plan.reps;
      p.candidates = p.finds.filter((f) => p.setup.picked.includes(f.id)).map((f, i) => ({
        id: f.id, name: f.name, domain: f.domain, by: "Agent", why: f.why, fits: fitWord(f.fit) !== "drop", whyNot: fitWord(f.fit) === "drop" ? f.why : undefined, ...(f.icps?.length ? { icps: f.icps } : {}),
        starts: f.signal === "Site visit" ? "interested" : "target", owner: reps.length ? reps[i % reps.length]! : "–",
      }));
      p.setup.step = 4;
    });
    toast("Proposed to sales");
  },
  /** Setup › Goal (live): who signs for sales. A HubSpot owner or a name typed in. */
  setSalesLead(name: string) {
    set((p) => { const n = name.trim(); p.plan.salesLead = n; p.plan.reps = p.plan.reps.filter((r) => r !== n); p.team ??= [];
      const m = p.team.find((x) => x.name === n); if (m) m.role = "Sales manager"; else if (n) p.team.push({ id: `m-${uid()}`, name: n, title: "Sales lead", role: "Sales manager" }); });
  },
  /** Setup › Goal: the reps, typed in until HubSpot's owners replace them. */
  /** Setup › Goal: a rep's work email, so hand-offs reach them directly in Slack (a team row; HubSpot's owners fill it too). */
  setRepEmail(name: string, email: string) {
    set((p) => { const e = email.trim().toLowerCase(); p.team ??= []; const m = p.team.find((x) => x.name === name);
      if (m) m.email = e; else p.team.push({ id: `m-${uid()}`, name, title: "Sales rep", role: "Rep", email: e }); });
  },
  setReps(reps: string[]) { set((p) => { p.plan.reps = [...new Set(reps.map((r) => r.trim()).filter(Boolean))]; }); },
  /** Setup › Find accounts: the rows picked from an Outbound table (or ABM's suggestions) become the list to agree
   * with sales. Every one starts kept; dropping is one click in the next step.
   */
  useAccounts(rows: { name: string; domain: string; employees?: number; industry?: string; why?: string; fit?: number; signal?: string; icps?: string[] }[]) {
    set((p) => {
      const have = new Map(p.finds.map((f) => [f.domain, f]));
      const ids: string[] = [];
      for (const r of rows) {
        const d = r.domain.toLowerCase(); let f = have.get(d);
        if (!f) { f = { id: `f-${uid()}`, name: r.name || d, domain: d, employees: r.employees ?? 0, industry: r.industry ?? "", fit: r.fit ?? 0.8, why: r.why ?? "", signal: r.signal ?? "–", tab: "fit" }; p.finds.push(f); have.set(d, f); }
        if (r.icps?.length) f.icps = [...new Set([...(f.icps ?? []), ...r.icps])];
        ids.push(f.id);
      }
      p.setup.picked = ids;
      const reps = p.plan.reps;
      p.candidates = ids.map((id, i) => { const f = p.finds.find((x) => x.id === id)!; return {
        id, name: f.name, domain: f.domain, by: "You", why: f.why, fits: true, decision: "agreed" as const, ...(f.icps?.length ? { icps: f.icps } : {}),
        starts: f.signal === "Site visit" ? "interested" as const : "target" as const, owner: reps.length ? reps[i % reps.length]! : "–" }; });
      p.setup.step = 4;
    });
  },
  /** Setup › Agree with sales: the marketer confirms sales agreed. No second signature, no link. */
  confirmSales(salesLead: string, note: string) {
    set((p) => {
      const n = salesLead.trim(); if (n) p.plan.salesLead = n;
      for (const c of p.candidates) c.decision ??= "agreed";
      const at = nowIso();
      p.plan.signed = { marketing: { who: p.plan.lead || "You", at }, sales: { who: n || "Sales", at, markedBy: p.plan.lead || "You" } };
      if (note.trim()) p.weekly.decisions = note.trim();
      p.setup.step = 5;
    });
    toast("Marked agreed by you");
  },
  setOwner(cid: string, owner: string) { set((p) => { const c = p.candidates.find((x) => x.id === cid); if (c) c.owner = owner; }); },
  connect(k: "hubspot" | "slack" | "tag" | "linkedin") { set((p) => { p.setup.connected[k] = true; }); toast("Connected"); },
  startAbm() {
    set((p) => {
      const agreed = p.candidates.filter((c) => c.decision === "agreed");
      const lv = isLive() ? { by: "You", quarter: p.plan.quarter } : undefined;   // the marketer added them, not the sales lead
      p.accounts = agreed.map((c, i) => { const f = p.finds.find((x) => x.id === c.id); return startAccount({ ...c, industry: f?.industry, employees: f?.employees, icps: c.icps ?? f?.icps }, i, lv); });
      p.setup.done = true; p.nextList.signed = new Date().toISOString(); p.candidates = []; withEngine(p);
      for (const pl of p.plays as (Play & RunState)[]) if (pl.on && pl.graph) goLive(p, pl, true);
      runTick(p, Date.now(), isLive());
    });
    toast(`ABM started on ${state.accounts.length} accounts`, "/abm");
  },

  // ---- ads, creatives, pages ----
  markFirst(k: "approved" | "journey") { if (state.firstSteps?.[k]) return; set((p) => { (p.firstSteps ??= {})[k] = true; }); },
  approveCreative(id: string) { set((p) => { const c = p.creatives.find((x) => x.id === id); if (c) c.status = "approved"; (p.firstSteps ??= {}).approved = true; }); toast("Creative approved"); },
  /** A creative the person writes (live starts with none): theirs, so it's approved at once. */
  addCreative(c: { stage: Stage; headline: string; sub: string }) {
    const tint: Record<Stage, string> = { target: "linear-gradient(135deg,#1e3a8a,#3d4ee6)", aware: "linear-gradient(135deg,#0f6b4a,#1f9d6b)", interested: "linear-gradient(135deg,#9a5b00,#e0a93b)", sales: "linear-gradient(135deg,#7f1d1d,#be185d)", opportunity: "linear-gradient(135deg,#134e4a,#0f8a5f)", won: "linear-gradient(135deg,#312e81,#6d28d9)" };
    set((p) => { const n = p.creatives.filter((x) => x.stage === c.stage && !x.accountId).length; p.creatives.push({ id: `cr-${Date.now().toString(36)}`, name: `${STAGE_LABEL[c.stage]}${n ? ` · ${n + 1}` : ""}`, stage: c.stage, headline: c.headline.trim(), sub: c.sub.trim(), tint: tint[c.stage], status: "approved" }); });
    toast("Creative added");
  },
  approvePage(id: string) {
    set((p) => {
      const pg = p.pages.find((x) => x.id === id); if (!pg) return; pg.status = "live"; (p.firstSteps ??= {}).approved = true;
      // The same page is a step in its account's play: one approval.
      for (const pl of p.plays) if (pg.accountId && pl.cells[pg.accountId]?.page) { pl.cells[pg.accountId]!.page = { state: "ok", v: "Live", s: "Approved just now" }; if (pl.page?.accountId === pg.accountId) pl.page.approved = nowIso(); }
    });
    toast("Page is live");
  },
  editPage(id: string, t: { h1: string; sub: string; proof: string; cta: string }) { set((p) => { const pg = p.pages.find((x) => x.id === id); if (pg) Object.assign(pg, t); }); toast("Page saved"); },
  pausePage(id: string, on: boolean) { set((p) => { const pg = p.pages.find((x) => x.id === id); if (pg) pg.status = on ? "live" : "paused"; }); toast(on ? "Page is live again" : "Paused: they see your normal page"); },
  setCampaign(id: string, status: "live" | "ready" | "off") { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c) c.status = status; }); toast(status === "live" ? "Campaign is live" : "Campaign paused"); },
  oneToOne(accountId: string) {
    set((p) => {
      const a = p.accounts.find((x) => x.id === accountId)!;
      if (!p.creatives.some((c) => c.accountId === accountId)) p.creatives.push({ id: `cr-${accountId}`, name: `${a.name} · 1:1`, stage: a.stage, accountId, headline: a.report?.angle?.text?.split(/(?<=\.)\s/)[0] ?? a.research.help[0]?.fit ?? `For ${a.name}`, sub: `Names ${a.name} · from research`, tint: "linear-gradient(135deg,#312e81,#6d28d9)", status: "waiting" });
      p.campaigns.unshift({ id: `ca-${accountId}`, name: `${a.name} · 1:1`, stage: a.stage, accountId, creativeId: `cr-${accountId}`, daily: 30, status: "ready", impressions: 0, clicks: 0, spend: 0 });
    });
    toast("1:1 campaign ready: approve its creative to go live");
  },
  personalise(accountId: string) {
    set((p) => {
      const a = p.accounts.find((x) => x.id === accountId)!;
      p.pages.unshift({ id: `pg-${accountId}`, name: a.name, stage: a.stage, kind: "1:1", accountId, accounts: 1, status: "waiting", h1: `${a.name}: ${a.research.help[0]?.goal.toLowerCase() ?? "every contract in one place"}`, sub: a.research.help[0]?.fit ?? "", cta: "See it with your contracts", proof: a.research.help[0]?.proof ?? "", uses: a.findings.slice(0, 2).map((f) => f.title), visits: 0, visitors: [] });
    });
    toast("Page written by your Claude: approve it to go live");
  },

  // ---- stages ----
  moveStage(id: string, to: Stage, why: string, by = me()) {
    set((p) => {
      const a = acc(p, id); if (a.stage === to) return;
      a.stage = to; a.history.push({ to, at: nowIso(), why, by }); a.latest = why;
      if (by !== "Agent" && by !== "Engine") a.lockUntil = new Date(Date.now() + 14 * 864e5).toISOString();
      if (to === "sales") a.next = { who: "sales", text: "Accept the hand-off" };
      a.notes.unshift({ id: uid(), at: nowIso(), by, kind: "marketing", text: `Moved to ${STAGE_LABEL[to]}: ${why}` });
      if (to === "sales" && !a.handoff) a.handoff = { at: nowIso(), to: a.owner, holdUntil: p.handoffSet?.check && !/demo/i.test(why) ? new Date(Date.now() + (p.handoffSet.holdHours * 36e5)).toISOString() : undefined };
    });
    const a = accById(state, id)!;
    toast(to === "sales" ? (a.handoff?.holdUntil ? `${a.name}: brief ready for you to check · goes to ${a.owner} in ${state.handoffSet!.holdHours} hours` : `${a.name} handed off to ${a.owner}${slackWord()}`) : `${a.name} moved to ${STAGE_LABEL[to]}`);
  },
  acceptHandoff(id: string) { set((p) => { const a = acc(p, id); if (a.handoff) a.handoff.accepted = nowIso(); a.sales.unshift({ at: nowIso(), text: `${a.owner} accepted the hand-off` }); if (a.next.text === "Accept the hand-off") a.next = { who: "sales", text: "First call" }; }); },
  notNow(id: string, reason: string) {
    const then = state.handoffSet?.reasons.find((x) => x.text === reason)?.then ?? "Marketing keeps warming";
    set((p) => { const a = acc(p, id); if (a.handoff) { a.handoff.notNow = reason; a.handoff.holdUntil = undefined; } a.stage = "interested"; a.history.push({ to: "interested", at: nowIso(), why: `Sales: not now (${reason})`, by: a.owner });
      a.next = { who: "marketing", text: then === "Back in 30 days" ? "Back to sales in 30 days" : then === "To the weekly review" ? "Decide at the weekly review" : "Keep warming the buying group" };
      if (then === "Back in 30 days") a.lockUntil = new Date(Date.now() + 30 * 864e5).toISOString(); });
    toast(`Back with marketing · ${then.toLowerCase()}`);
  },
  saveBrief(id: string, text: string) { set((p) => { const a = acc(p, id); if (a.handoff) a.handoff.brief = text.trim() || undefined; }); toast("Brief saved"); },
  sendHandoffNow(id: string) {
    set((p) => { const a = acc(p, id); if (a.handoff) { a.handoff.holdUntil = undefined; a.handoff.at = nowIso(); } });
    // Never "Sent" when nothing can carry it.
    const who = accById(state, id)!.owner;
    toast(isLive() && !state.setup.connected.slack ? `Not sent: connect Slack · tell ${who} yourself` : isLive() ? `Going to ${who} in Slack` : `Sent to ${who}${slackWord()}`);
  },

  // ---- hand-offs, tasks, contact limits, team ----
  setHandoffSet(x: Partial<HandoffSet>) { set((p) => { Object.assign(p.handoffSet!, x); }); },
  setReason(i: number, then: string) { set((p) => { p.handoffSet!.reasons[i]!.then = then; }); },
  setLimits(x: Partial<Limits>) { set((p) => { Object.assign(p.limits!, x); }); },
  setMember(id: string, x: Partial<Member>) { set((p) => { const m = p.team!.find((y) => y.id === id); if (m) Object.assign(m, x); }); },
  invite(name: string, email: string, role: Member["role"]) { if (!name.trim()) return; set((p) => { p.team!.push({ id: uid(), name: name.trim(), title: "", role, email, invited: nowIso() }); }); toast(`Invite sent to ${email || name}`); },
  addTask(text: string, owner: string, due: string, accountId?: string) { if (!text.trim()) return; set((p) => { (p.tasks ??= []).push({ id: uid(), text: text.trim(), owner, due, week: "this", accountId }); }); },
  setTask(id: string, x: Partial<Task>) { set((p) => { const t = p.tasks?.find((y) => y.id === id); if (t) Object.assign(t, x); }); },
  removeTask(id: string) { set((p) => { p.tasks = (p.tasks ?? []).filter((y) => y.id !== id); }); },
  carryOver(id: string) { set((p) => { const t = p.tasks?.find((y) => y.id === id); if (!t || p.tasks!.some((y) => y.week === "this" && y.text === t.text)) return; p.tasks!.push({ ...t, id: uid(), week: "this", done: false, note: undefined }); }); toast("Carried over to this week"); },
  newAngle(id: string) { const a = accById(state, id)!; flow.addTask(`New angle for ${a.name}`, state.plan.lead, "Fri", id); toast("Task added: new angle"); },
  dropAtRepick(id: string) { set((p) => { acc(p, id).next = { who: "marketing", text: "Drop at the next re-pick" }; }); toast("On the list meeting as a drop"); },
  shareFinding(id: string, fid: string, how: string) { set((p) => { const f = acc(p, id).findings.find((x) => x.id === fid); if (f) f.used = true; }); toast(how); },
  tellRep(id: string, text: string) { const a = accById(state, id)!; flow.comment(id, `@${a.owner} ${text}`); },
  sendReport() { set((p) => { p.reportSent = nowIso(); }); toast(isLive() ? "Report marked as sent · share it with sales yourself" : `This month’s report sent to ${state.plan.lead} and ${state.plan.salesLead} (Slack)`); },
  /** New campaign: one flow in 3 steps saves it as a draft ("Ready to start"); nothing spends until it is started. */
  createCampaign(c: Omit<Campaign, "id" | "status" | "impressions" | "clicks" | "spend">, id = `ca-${uid()}`) { set((p) => { p.campaigns.unshift({ ...c, id, status: "ready", impressions: 0, clicks: 0, spend: 0 }); }); toast("Campaign saved as a draft · nothing spends until you start it"); return id; },
  /** Edit from the campaign page: the same 3 steps, saved over the draft. */
  updateCampaign(id: string, patch: Partial<Omit<Campaign, "id" | "status" | "impressions" | "clicks" | "spend">>) { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c) { Object.assign(c, patch); if (!patch.lookalikes && "lookalikes" in patch) delete c.lookalikes; } }); toast("Campaign saved"); },
  /** "Make an ad just for <company>" in New campaign: the Creatives agent drafts a 1:1 ad, you approve it. Returns its id. */
  makeAdFor(accountId: string): string {
    const id = `cr-${accountId}`;
    set((p) => { const a = p.accounts.find((x) => x.id === accountId); if (!a || p.creatives.some((c) => c.id === id)) return;
      p.creatives.push({ id, name: `${a.name} · 1:1`, stage: a.stage, accountId, headline: a.report?.angle?.text?.split(/(?<=\.)\s/)[0] ?? a.research.help[0]?.fit ?? `For ${a.name}`, sub: `Names ${a.name} · from research`, tint: "linear-gradient(135deg,#312e81,#6d28d9)", status: "waiting" }); });
    return id;
  },
  approveCampaign(id: string) { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c) { c.status = "live"; c.since = nowIso(); } (p.firstSteps ??= {}).approved = true; }); toast("Campaign is live"); },
  setLi(id: string, li: LiSetup) { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c) { c.li = li; if (li.budget.kind === "daily") c.daily = li.budget.daily; } }); },
  setCampaignCreative(id: string, creativeId: string) { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c) c.creativeId = creativeId; }); },
  renameCampaign(id: string, name: string) { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c && name.trim()) c.name = name.trim().slice(0, 100); }); },
  setDaily(id: string, daily: number) { set((p) => { const c = p.campaigns.find((x) => x.id === id); if (c) c.daily = daily; }); toast(`Budget: $${daily} a day`); },
  // The canvas: edit a draft graph, publish it (its Do blocks become the Runs columns), run one block now.
  editGraph(playId: string, g: Graph) { set((p) => { p.plays.find((x) => x.id === playId)!.gdraft = g; }); },
  discardGraph(playId: string) { set((p) => { p.plays.find((x) => x.id === playId)!.gdraft = undefined; }); toast("Draft discarded"); },
  publishGraph(playId: string, runExisting = true): boolean {
    const pl0 = state.plays.find((x) => x.id === playId)!; const g = pl0.gdraft; if (!g) return false;
    const bad = problems(g); if (bad.length) { toast(`Can’t publish yet: ${bad[0]}`); return false; }
    let started = 0;
    set((p) => { const pl = p.plays.find((x) => x.id === playId)! as Play & RunState & { graphs?: Record<number, Graph> }; pl.graph = pl.gdraft; pl.gdraft = undefined; pl.version = (pl.version ?? 1) + 1;
      (pl.graphs ??= {})[pl.version] = pl.graph!;
      const keys = stepKeys(pl.graph!);
      pl.steps = doOrder(pl.graph!).map((x) => { const t = TPL[x.tpl ?? ""]; return { key: keys[x.id] ?? x.tpl ?? x.id, name: t?.name ?? "Step", kind: t?.kind ?? "to", sub: x.approval ?? t?.sub ?? "" }; });
      const before = pl.runs?.length ?? 0; goLive(p, pl, runExisting); started = (pl.runs?.length ?? 0) - before; runTick(p, Date.now(), isLive()); });
    const pl = state.plays.find((x) => x.id === playId)!; toast(`${pl.name} v${pl.version} is live${started ? ` · running on ${started} account${started === 1 ? "" : "s"}` : " · runs as accounts come in"}`); return true;
  },
  runNow(playId: string, stepKey: string, accountId: string) {
    set((p) => { const pl = p.plays.find((x) => x.id === playId)!; (pl.cells[accountId] ??= {})[stepKey] = { state: "run", v: "Running", s: "Started by hand" }; });
    const a = accById(state, accountId)!; toast(`${TPL[stepKey]?.name ?? "Step"} running for ${a.name}`);
  },
  /** Walk the play for up to 3 accounts: waits skipped, approvals assumed, nothing sent or saved. */
  testPlay(playId: string): TestPath[] { const pl = state.plays.find((x) => x.id === playId)!; const g = pl.gdraft ?? pl.graph; return g ? testPath(state, pl, g) : []; },
  /** Mail tools connected: the key itself stays on the server; the document only knows which and test or live. */
  /** The Instantly campaign approved ABM emails go into. */
  setEmailCampaign(c: { id: string; name: string; app?: "instantly" | "smartlead" } | undefined) { set((p) => { p.setup.emailCampaign = c; }); },
  setMailTool(app: import("./abm-flow").MailVia, mode: "test" | "live" | undefined) { set((p) => { p.setup.mailTools = { ...(p.setup.mailTools ?? {}), [app]: mode }; if (!mode && p.setup.mailSigned) delete p.setup.mailSigned[app]; }); },
  /** A webhook signing secret was saved on the server (or removed); the document only knows that one is there. */
  setMailSigned(app: import("./abm-flow").MailVia, on: boolean) { set((p) => { p.setup.mailSigned = { ...(p.setup.mailSigned ?? {}), [app]: on || undefined }; }); },
  /** Approve one piece of mail or gift (with the address typed for a postcard). Live: the worker sends it on the
   *  customer's own account within a minute. Demo: it's marked sent with a made-up reference. */
  approveMail(id: string, address?: import("./abm-flow").Addr, message?: string) {
    set((p) => {
      const m = (p.mail ?? []).find((x) => x.id === id); if (!m || m.status !== "waiting") return;
      if (address) m.address = address; if (message?.trim()) m.message = message.trim();
      m.status = "approved"; m.by = me(); (p.firstSteps ??= {}).approved = true;
      const pl = p.plays.find((x) => x.id === m.playId); if (pl) (pl.cells[m.accountId] ??= {})[m.stepKey] = { state: "ok", v: "Approved", s: isLive() ? "Sending" : "Sent" };
      if (!isLive()) { m.status = "sent"; m.sentAt = nowIso(); m.ref = `${m.via}_demo${uid()}`; m.expected = m.kind !== "gift" ? new Date(Date.now() + 5 * DAY).toISOString().slice(0, 10) : undefined; m.link = m.kind === "gift" ? "https://gifts.example/demo" : undefined;
        const ac = p.accounts.find((x) => x.id === m.accountId); ac?.notes.unshift({ id: `${m.accountId}-n${uid()}`, at: nowIso(), by: "Agent", kind: "agent", text: `${MAIL_KIND[m.kind]} sent to ${m.to.name}${m.test ? " (test, nothing mailed)" : ""}` }); }
      runTick(p, Date.now(), isLive());
    });
    toast(isLive() ? "Approved · sending" : "Approved · sent");
  },
  /** Approve a rep post or brief your Claude wrote: a brief goes to the rep in Slack; a post goes to the rep to share
   * from their own LinkedIn.
   */
  approveAsk(id: string, text?: string, subject?: string) {
    let email = false;
    set((p) => {
      const k = (p.asks ?? []).find((x) => x.id === id); if (!k || k.status !== "waiting") return;
      if (text?.trim()) k.text = text.trim(); if (subject?.trim()) k.subject = subject.trim(); k.status = "approved"; k.by = me(); (p.firstSteps ??= {}).approved = true;
      const a = p.accounts.find((x) => x.id === k.accountId);
      if (k.kind === "email") {
        // Live: the worker adds it to the customer's Instantly campaign; demo: it counts as sent.
        email = true; if (!isLive()) k.sentAt = nowIso();
        const open = (p.asks ?? []).filter((x) => x.nodeId === k.nodeId && x.accountId === k.accountId && x.playId === k.playId && (x.status === "waiting" || x.status === "writing")).length;
        const pl = p.plays.find((x) => x.id === k.playId); if (pl) (pl.cells[k.accountId] ??= {})[k.stepKey] = open ? { state: "wait", v: `${open} to review`, s: "Emails" } : { state: "ok", v: isLive() ? "Sending" : "Sent", s: "Through your sender" };
        runTick(p, Date.now(), isLive()); return;
      }
      const pl = p.plays.find((x) => x.id === k.playId); if (pl) (pl.cells[k.accountId] ??= {})[k.stepKey] = { state: "ok", v: k.kind === "brief" ? "Sent" : "Ready to share", s: `To ${a?.owner ?? "the rep"}` };
      if (a) (p.tells ??= []).unshift({ id: `tl-${uid()}`, accountId: a.id, owner: a.owner, at: nowIso(), text: k.kind === "brief" ? `Brief for ${a.name}:\n${k.text}` : `A post to share from your LinkedIn, about ${a.name}'s world:\n${k.text}`, sent: isLive() ? undefined : nowIso() });
      runTick(p, Date.now(), isLive());
    });
    toast(email ? (isLive() ? "Approved · it goes out through your sender" : "Approved · sent") : "Approved · sent to the rep");
  },
  skipAsk(id: string) { set((p) => { const k = (p.asks ?? []).find((x) => x.id === id); if (!k || k.status === "approved") return; k.status = "skipped"; k.note = "Not used: you skipped it"; k.by = me();
    const pl = p.plays.find((x) => x.id === k.playId); if (pl) (pl.cells[k.accountId] ??= {})[k.stepKey] = { state: "off", v: "Not used", s: "Skipped" }; runTick(p, Date.now(), isLive()); }); },
  skipMail(id: string, note = "Not sent: you skipped it") {
    set((p) => { const m = (p.mail ?? []).find((x) => x.id === id); if (!m || m.status !== "waiting") return; m.status = "skipped"; m.note = note; m.by = me();
      const pl = p.plays.find((x) => x.id === m.playId); if (pl) (pl.cells[m.accountId] ??= {})[m.stepKey] = { state: "off", v: "Not sent", s: "Skipped" }; runTick(p, Date.now(), isLive()); });
  },
  /** Run by hand on chosen accounts. */
  runPlayOn(playId: string, ids: string[]) { set((p) => { const pl = p.plays.find((x) => x.id === playId)! as Play & RunState; runOn(p, pl, ids); runTick(p, Date.now(), isLive()); }); toast(`Running on ${ids.length} account${ids.length === 1 ? "" : "s"}`); },
  /** A ready-made play as a draft on the canvas. */
  newPlayFrom(key: string) {
    const t = PLAY_TEMPLATES.find((x) => x.key === key)!; const id = `play-${uid()}`;
    set((p) => { p.plays.push({ id, name: t.name, stage: t.stage, stops: `it moves on from ${STAGE_LABEL[t.stage]}`, on: false, steps: [], cells: {}, version: 0, flow: [], graph: { nodes: [], edges: [] }, gdraft: graphFromTemplate(t) }); });
    return id;
  },
  newPlay(stage: Stage) { const id = `play-${uid()}`; set((p) => { p.plays.push({ id, name: `New play for ${STAGE_LABEL[stage]}`, stage, stops: `it moves on from ${STAGE_LABEL[stage]}`, on: false, steps: [], cells: {}, version: 0, flow: [], graph: { nodes: [], edges: [] }, gdraft: { nodes: [{ id: "start", kind: "start", x: 40, y: 260, start: { stage: true, picked: [], only: "all", leaveDays: 45 } }], edges: [] } }); }); return id; },
  renamePlay(playId: string, name: string) { set((p) => { p.plays.find((x) => x.id === playId)!.name = name; }); },
  turnOnAll() { set((p) => { for (const pl of p.plays) pl.on = true; }); toast(`${state.plays.length} plays on · nothing reaches a buyer without your approval`); },

  // ---- the engine: corrections ----
  /** Ignore a signal (wrong company, our partner…). If the account no longer meets its stage, move it back with the reason. */
  ignoreSignal(id: string, sid: string, why: string, by = me()) {
    set((p) => { const a = acc(p, id); const s = a.signals?.find((x) => x.id === sid); if (!s) return; s.ignored = { by, why };
      const to = evaluate(p.rules!, a); if (STAGES_ORDER.indexOf(to) < STAGES_ORDER.indexOf(a.stage) && (a.stage === "interested" || a.stage === "aware")) { a.stage = to; a.history.push({ to, at: nowIso(), why: `Signal ignored: ${why}`, by }); } });
    toast("Signal ignored · the score is updated");
  },
  countSignal(id: string, sid: string) { set((p) => { const s = acc(p, id).signals?.find((x) => x.id === sid); if (s) s.ignored = undefined; }); toast("Counted again"); },
  confirmMatch(id: string, sid: string, yes: boolean) { set((p) => { const a = acc(p, id); const s = a.signals?.find((x) => x.id === sid); if (!s) return; if (yes) s.confirmed = true; else a.signals = a.signals!.filter((x) => x.id !== sid); }); toast(yes ? "Counted for this account" : "Removed: not this company"); },
  /** Undo the last stage move. A taken-back hand-off tells the rep. HubSpot moves change in HubSpot. */
  undoMove(id: string, why: string, by = me()) {
    let rep = "";
    set((p) => { const a = acc(p, id); if (a.history.length < 2) return; const last = a.history[a.history.length - 1]!; if (last.by === "HubSpot") return;
      const prev = a.history[a.history.length - 2]!; a.stage = prev.to; a.history.push({ to: prev.to, at: nowIso(), why: `Undone: ${why}`, by }); a.lockUntil = new Date(Date.now() + 14 * 864e5).toISOString();
      if (last.to === "sales" && a.handoff) { rep = a.handoff.to; a.handoff = undefined; } a.latest = `Undone: ${why}`; });
    toast(rep ? `Moved back · ${rep} was told it was taken back` : "Moved back · kept there for 14 days");
  },
  setPriority(ids: string[], pr: Priority) { set((p) => { for (const id of ids) acc(p, id).priority = pr; }); toast(`Priority set to ${pr}`); },
  setOwners(ids: string[], owner: string) { set((p) => { for (const id of ids) acc(p, id).owner = owner; }); toast(`Owner: ${owner}`); },
  comment(id: string, text: string, by = me()) { if (!text.trim()) return; set((p) => { const a = acc(p, id); (a.comments ??= []).push({ id: uid(), at: nowIso(), by, text: text.trim() }); });
    const m = text.match(/@([A-Z][a-z]+ [A-Z]\.)/); if (m) toast(`${m[1]} gets it in Slack`); },
  // Rules: a draft, a preview, apply (hand-off changes need sales to sign), versions to roll back to.
  draftRules(patch: Partial<Rules>) { set((p) => { p.ruleDraft = { ...(p.ruleDraft ?? structuredClone(p.rules!)), ...patch }; }); },
  discardDraft() { set((p) => { p.ruleDraft = undefined; }); },
  signDraft(by: string) { set((p) => { if (!p.ruleDraft) return; (p.ruleDraft.signed ??= []).push({ by, at: nowIso() }); }); },
  applyRules(by = me()) {
    set((p) => { if (!p.ruleDraft) return; const old = p.rules!; p.ruleVersions = [old, ...(p.ruleVersions ?? [])]; p.rules = { ...p.ruleDraft, version: old.version + 1, note: `by ${by}` }; p.ruleDraft = undefined;
      for (const a of p.accounts) { const to = evaluate(p.rules, a); if (to !== a.stage) { a.history.push({ to, at: nowIso(), why: `Rules v${p.rules.version}`, by: "Engine" }); a.stage = to; if (to === "sales" && !a.handoff) a.handoff = { at: nowIso(), to: a.owner }; } } });
    toast(`Rules v${state.rules!.version} applied`);
  },
  rollback(version: number) { set((p) => { const v = p.ruleVersions?.find((x) => x.version === version); if (!v) return; p.ruleDraft = { ...structuredClone(v), signed: [] }; }); toast(`v${version} loaded as a draft: preview it, then apply`); },

  // ---- buying group ----
  addPerson(id: string, x: { name: string; title: string; role?: Role; email?: string; linkedin?: string; by: string }) {
    set((p) => { const a = acc(p, id); a.people.push({ id: uid(), name: x.name, title: x.title, role: x.role, email: x.email, emailOk: x.email ? true : undefined, linkedin: x.linkedin, source: `Added by ${x.by}`, engagement: "none" }); });
    toast(`${x.name} added to the buying group`);
  },
  setRole(id: string, personId: string, role?: Role) { set((p) => { const a = acc(p, id); const x = a.people.find((y) => y.id === personId); if (x) x.role = role; }); },
  removePerson(id: string, personId: string) { set((p) => { const a = acc(p, id); const x = a.people.find((y) => y.id === personId); if (!x) return; a.people = a.people.filter((y) => y.id !== personId); a.others.push({ ...x, role: undefined }); }); },
  promote(id: string, personId: string, role?: Role) { set((p) => { const a = acc(p, id); const x = a.others.find((y) => y.id === personId); if (!x) return; a.others = a.others.filter((y) => y.id !== personId); a.people.push({ ...x, role }); }); },
  /** The agent looks for someone for a missing role (demo: finds one at once). */
  findPerson(id: string, role: Role) {
    // Live: the worker searches for the role (the same search the plays use, paid at cost) and adds who it finds.
    if (isLive()) { this.askPeople([id], [role]); return; }
    const names: Record<Role, [string, string]> = { Champion: ["Jordan T.", "Head of Operations"], "Economic buyer": ["Maya L.", "Finance Director"], Technical: ["Leo B.", "IT Lead"], User: ["Nina C.", "Contracts Coordinator"], Procurement: ["Paige Shaw", "Procurement Lead"] };
    const [name, title] = names[role];
    set((p) => { const a = acc(p, id); a.people.push({ id: uid(), name, title, role, source: "Found by agent", emailOk: true, engagement: "none", latest: "Found today" }); });
    toast(`Found ${name}, ${title}`);
  },

  /** Live: ask the worker to find these roles at these accounts (all missing ones when roles is left out). */
  askPeople(ids: string[], roles?: Role[]) {
    let n = 0;
    set((p) => { for (const id of ids) { const a = acc(p, id); const want = roles ?? missingRoles(a); if (!want.length) continue; n++;
      a.peopleAsked = { roles: [...new Set([...(a.peopleAsked?.roles ?? []), ...want])], at: nowIso(), play: a.peopleAsked?.play }; } });
    toast(n === 1 ? `Looking for ${roles?.length === 1 ? `a ${roles[0]!.toLowerCase()}` : "the missing roles"} · they show here in a few minutes` : `Looking at ${n} accounts · people show here in a few minutes`);
  },
  findMissing() {
    const gaps = state.accounts.filter((a) => missingRoles(a).length && !a.peopleAsked);
    if (isLive()) { this.askPeople(gaps.map((a) => a.id)); return; }
    for (const a of gaps) this.findPerson(a.id, missingRoles(a)[0]!);
  },

  // ---- research ----
  setSchedule(id: string, s: Schedule) { set((p) => { acc(p, id).schedule = s; }); toast("Research schedule saved"); },
  runCheck(id: string) {
    if (isLive()) { set((p) => { acc(p, id).checkAsked = nowIso(); }); toast("Checking now · the report lands in a minute or two"); return; }
    set((p) => {
      const a = acc(p, id); const n = a.checks.length; const pick = DEMO_FINDS[n % DEMO_FINDS.length]!;
      const f = { id: uid(), at: nowIso(), source: pick[0], title: pick[1], detail: pick[2], why: pick[3] };
      a.findings.unshift(f); a.checks.unshift({ id: uid(), at: nowIso(), found: 1 });
      a.notes.unshift({ id: uid(), at: nowIso(), by: "Agent", kind: "agent", text: f.title });
    });
    toast("Checked 9 sources: 1 new finding");
  },
  markSeen(id: string) { set((p) => { acc(p, id).seenAt = nowIso(); }); },
  useFinding(id: string, fid: string) { set((p) => { const f = acc(p, id).findings.find((x) => x.id === fid); if (f) f.used = true; }); toast("Added to the account’s play"); },
  addNote(id: string, text: string, by = me()) { if (!text.trim()) return; set((p) => { acc(p, id).notes.unshift({ id: uid(), at: nowIso(), by, kind: "marketing", text: text.trim() }); }); },

  // ---- plays ----
  approveCell(playId: string, accountId: string, stepKey: string) {
    const ak = (state.asks ?? []).find((x) => x.playId === playId && x.accountId === accountId && x.stepKey === stepKey && x.status === "waiting");
    if (ak) { this.approveAsk(ak.id); return; }
    set((p) => {
      const pl = p.plays.find((x) => x.id === playId)!; const c = pl.cells[accountId]?.[stepKey]; if (!c) return;
      pl.cells[accountId]![stepKey] = { state: "ok", v: "Live", s: "Approved just now" }; (p.firstSteps ??= {}).approved = true;
      if (stepKey === "page") { const pg = p.pages.find((x) => x.accountId === accountId); if (pg) pg.status = "live"; }
      if (pl.page?.accountId === accountId) pl.page.approved = nowIso();
      const next = pl.steps[pl.steps.findIndex((s) => s.key === stepKey) + 1];
      if (next && pl.cells[accountId]![next.key]?.state === "run") pl.cells[accountId]![next.key] = { state: "ok", v: "Sent", s: "Just now" };
    });
    toast("Approved: it’s live");
  },
  /** Turn on: the first time asks whether to run on the accounts already in (runExisting); after that it resumes. */
  togglePlay(playId: string, runExisting?: boolean) {
    const cur = state.plays.find((x) => x.id === playId);
    if (cur && !cur.on && (!cur.graph || !cur.version)) { toast("Publish the play first, then turn it on"); return; }
    set((p) => { const pl = p.plays.find((x) => x.id === playId)! as Play & RunState;
      if (pl.on) { pl.on = false; return; }
      if (runExisting !== undefined || !pl.liveAt) { goLive(p, pl, runExisting ?? true); runTick(p, Date.now(), isLive()); } else pl.on = true; });
  },

  // ---- the list, with sales ----
  /** Plan your accounts: companies found or typed in after ABM started are proposed, each waiting for sales'
   *  Agree or Drop. Ones already on the list or already proposed are skipped. */
  proposeAccounts(rows: { name: string; domain: string; employees?: number; industry?: string; why?: string; fit?: number; signal?: string; icps?: string[] }[]) {
    const host = (v: string) => v.trim().toLowerCase().replace(/^[a-z]+:\/\//, "").replace(/^www\./, "").replace(/[/?#:].*$/, "");
    const nm = (v: string) => v.toLowerCase().replace(/[^a-z0-9]/g, "");
    const have = new Set([...state.accounts.map((a) => host(a.domain ?? "")), ...state.candidates.map((c) => host(c.domain))]);
    const names = new Set([...state.accounts.map((a) => nm(a.name)), ...state.candidates.map((c) => nm(c.name))]);
    const fresh = rows.map((r) => ({ ...r, domain: host(r.domain) })).filter((r) => /^[a-z0-9.-]+\.[a-z]{2,}$/.test(r.domain) && !have.has(r.domain) && !(r.name && names.has(nm(r.name))) && (have.add(r.domain), true));
    if (!fresh.length) { toast(rows.length === 1 ? "Already on the list" : "All of these are already on the list"); return 0; }
    set((p) => {
      const reps = p.plan.reps; const n0 = p.candidates.length;
      for (const [i, r] of fresh.entries()) {
        const id = `f-${uid()}`; const name = r.name || r.domain.split(".")[0]!.split(/[-_]+/).map((w) => w.replace(/^./, (c) => c.toUpperCase())).join(" ");
        if (!p.finds.some((f) => f.domain === r.domain)) p.finds.push({ id, name, domain: r.domain, employees: r.employees ?? 0, industry: r.industry ?? "", fit: r.fit ?? 0.8, why: r.why ?? "", signal: r.signal ?? "–", tab: "fit", ...(r.icps?.length ? { icps: r.icps } : {}) });
        const icps = r.icps?.length ? r.icps : p.finds.find((f) => f.domain === r.domain)?.icps;
        p.candidates.push({ id, name, domain: r.domain, by: "You", why: r.why || "Added by you", fits: true, starts: r.signal === "Site visit" ? "interested" : "target", owner: reps.length ? reps[(n0 + i) % reps.length]! : "–", ...(icps?.length ? { icps } : {}) });
      }
    });
    toast(`${fresh.length} proposed · agree them with sales below`);
    return fresh.length;
  },
  /** The agreed ones join the list now: each starts at its stage and that stage's play picks it up. */
  addAgreed() {
    const agreed = state.candidates.filter((c) => c.decision === "agreed"); if (!agreed.length) return;
    set((p) => {
      const lv = isLive() ? { by: "You", quarter: p.plan.quarter } : undefined;   // the marketer added them, not the sales lead
      const start = p.accounts.length;
      p.accounts.push(...agreed.map((c, i) => { const f = p.finds.find((x) => x.domain === c.domain); return startAccount({ ...c, industry: f?.industry, employees: f?.employees, icps: c.icps ?? f?.icps }, start + i, lv); }));
      p.candidates = p.candidates.filter((c) => !c.decision);
      withEngine(p); runTick(p, Date.now(), isLive());
    });
    toast(`${agreed.length} added to the list · ABM starts on them now`, "/abm/accounts");
  },
  agreeAll() { set((p) => { for (const c of p.candidates) c.decision ??= "agreed"; }); },
  /** Take accounts off the list: plays stop, waiting gifts/mail skipped; Undo puts them back. */
  removeAccounts(ids: string[], by = "You") { let n = 0; set((p) => { n = removeAccountsFrom(p, ids, by); }); if (n) toast(`Removed ${n} account${n === 1 ? "" : "s"} from ABM · plays stopped for ${n === 1 ? "it" : "them"}`); return n; },
  restoreAccounts(ids: string[]) { let n = 0; set((p) => { n = restoreAccountsTo(p, ids); }); if (n) toast(`${n} account${n === 1 ? "" : "s"} back in ABM`); return n; },
  pauseAccount(id: string, on: boolean, by = "You") { set((p) => { pauseAccountIn(p, id, on, by); }); toast(on ? "Paused · its plays stop until you resume" : "Resumed · plays pick it up on their next trigger"); },
  decide(cid: string, d: "agreed" | "dropped") { set((p) => { const c = p.candidates.find((x) => x.id === cid)!; c.decision = d; }); },
  signList() {
    const open = state.candidates.filter((c) => !c.decision).length;
    if (open) { toast(`${open} accounts still need sales’ answer`); return; }
    set((p) => { p.nextList.signed = nowIso(); });
    toast("Q1 list signed off. It starts on Jan 1.");
  },

  // ---- plan ----
  signPlan(side: "marketing" | "sales", who: string) { set((p) => { p.plan.signed[side] = { who, at: nowIso(), ...(side === "sales" ? { markedBy: p.plan.lead || "You" } : {}) }; }); },
  changePlan() { set((p) => { p.plan.signed = {}; }); toast("Plan open for changes: both of you sign again"); },
  setPlanCheck(k: "hot" | "interested" | "cold", s: Schedule) { set((p) => { p.plan.checks[k] = s; }); },

  // ---- weekly review ----
  setDecisions(t: string) { set((p) => { p.weekly.decisions = t; }); },
  sendNotes() { set((p) => { p.weekly.sent = nowIso(); }); toast("Notes sent to the team and added to each HubSpot record"); },
};

export const rolesOrder = (a: Account): (Person | Role)[] => ROLES.map((r) => a.people.find((x) => x.role === r) ?? r);
export const unseen = (a: Account) => newFindings(a).length;
