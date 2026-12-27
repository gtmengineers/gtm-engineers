// Everything a person does in ABM: targets, the buying committee, drafts and tasks, 1:1 programs, plays, pages, ads,
// assets, the tag, settings, and the demo's buttons (new signals, a reply, a week passing).
import { helpers } from "../store";
import { isLive } from "../mode";
import { accountFromRec, NEW_SIGNALS, personFromRec } from "../demo-lazy";
import type { CompanyRec } from "../abm-demo";
import { DAY, OWNERS } from "../abm-kit";
import { uid } from "../uid";
import { touchDate, type Channel, type ExitOutcome, type TemplateKey } from "../abm-program";
import { abmSnapshot, demoPost, emit, resetState, set, syncDemo } from "./state";
import { accOf, acct, claudeOn, find, now, nowIso, personOf, toast } from "./helpers";
import { draftChecks, fill } from "./guard";
import { accountReach, addCluster, startOne } from "./ads";
import { assetChecks, makePage, pageForAccount } from "./pages";
import { fire, settleTouch, startDraft } from "./programs";
import type { AbmSettings, Account, AssetKind, Campaign, Draft, PageVersion, Provider, Role, Tier, Touch } from "./types";
import { MIN_AUDIENCE } from "./types";

// ---- actions -------------------------------------------------------------------------------------------------------
const finding = new Set<string>();
export const isFinding = (accountId: string, role: string) => finding.has(`${accountId}:${role}`);
export const abm = {
  reset() { resetState(); emit(); syncDemo(); },

  /** Add Outbound records to ABM with a tier (and an owner). Customers and competitors are refused; tier 1 is capped. */
  addTargets(recs: Pick<CompanyRec, "id" | "name" | "domain" | "employees" | "country">[], tier: Tier, owner?: string) {
    let n = 0; let refused = 0;
    set((p) => {
      for (const r of recs) {
        let a = p.accounts.find((x) => x.id === r.id);
        if (a && (a.source === "customer" || a.source === "competitor")) { refused++; continue; }
        if (!a) { a = accountFromRec(r as CompanyRec, { source: "fit" }); p.accounts.push(a); }
        if (tier === 1 && a.tier !== 1 && p.accounts.filter((x) => x.tier === 1).length >= p.settings.tier1Max) { refused++; continue; }
        a.tier = a.tier ?? tier; if (owner) a.owner = owner; a.pickedAt ??= nowIso(); a.lastActivity ||= nowIso(); n++;
      }
    });
    toast(refused ? `Added ${n} to ABM · ${refused} left out (customer, competitor or tier 1 full).` : `Added ${n} account${n === 1 ? "" : "s"} to ABM.`, "/outbound/accounts?segment=targets");
    syncDemo();
    return n;
  },
  setTier(ids: string[], tier: Tier) { set((p) => { for (const id of ids) { const a = p.accounts.find((x) => x.id === id); if (a) a.tier = tier; } }); },
  setOwner(ids: string[], owner: string) { set((p) => { for (const id of ids) { const a = p.accounts.find((x) => x.id === id); if (a) a.owner = owner; } }); },
  unpick(ids: string[]) { set((p) => { for (const id of ids) { const a = p.accounts.find((x) => x.id === id); if (a) { delete a.tier; delete a.pickedAt; } } }); toast(`Removed ${ids.length} from ABM.`); },
  /** A company the visitor provider identified becomes a tier 3 target. */
  addVisitor(id: string) {
    let aid = "";
    set((p) => {
      const v = find(p.visitors, id);
      const have = p.accounts.find((a) => a.domain === v.domain);
      if (have) { have.tier ??= 3; aid = have.id; return; }
      aid = `v-${v.id}`;
      p.accounts.push({ id: aid, name: v.name, domain: v.domain, industry: v.industry, employees: v.employees, source: "net-new", fit: 70, why: "Visited your site", tier: 3, owner: p.settings.owners[0] ?? (isLive() ? "" : OWNERS[0]!), pickedAt: nowIso(), lastActivity: v.lastSeen });
      p.signals.unshift({ id: uid(), accountId: aid, kind: "visit", page: v.pages[0], high: v.pages.some((x) => x === "/pricing" || x === "/demo"), text: `Someone visited ${v.pages[0]}`, at: v.lastSeen });
    });
    toast("Added as a tier 3 target.", acct(aid));
  },

  /** Buying committee: people are Outbound person records, so finding or adding one adds the record too. */
  async findRole(accountId: string, role: Role) {
    if (isLive()) return;   // live finds real people on the server (abm-account LiveBody); this makes up demo names
    const a = accOf(abmSnapshot(), accountId); if (!a) return;
    const k = `${accountId}:${role}`; finding.add(k); emit();
    await new Promise((r) => setTimeout(r, 1500));
    try {
      const n = abmSnapshot().people.length;
      const first = ["Rosa", "Kai", "Iris", "Ben", "June", "Arlo"][n % 6]!; const last = ["N.", "V.", "H."][n % 3]!;
      const title = { "Economic buyer": "COO", Champion: "Head of Operations", Technical: "IT Manager", "Legal / procurement": "Legal Operations Lead", User: "Contract Manager" }[role];
      const r = await demoPost({ action: "person", domain: a.domain, company: a.name, name: `${first} ${last}`, title, email: `${first.toLowerCase()}.${last[0]!.toLowerCase()}@${a.domain.replace(/\.[a-z.]+$/, "")}.example`, role, emailStatus: "verified" });
      set((p) => { if (!p.people.some((x) => x.id === r.person.id)) p.people.push(personFromRec(r.person, accountId)); });
      toast(`Found ${first} ${last}, ${title} at ${a.name}.`, `${acct(accountId)}?tab=committee`);
    } catch (e) { toast((e as Error).message); }
    finally { finding.delete(k); emit(); }
  },
  async addPerson(accountId: string, x: { name: string; title: string; email: string; role?: Role }) {
    const a = accOf(abmSnapshot(), accountId); if (!a) return;
    const r = await demoPost({ action: "person", domain: a.domain, company: a.name, ...x, emailStatus: x.email ? "found" : undefined });
    set((p) => { if (!p.people.some((q) => q.id === r.person.id)) p.people.push(personFromRec(r.person, accountId)); else find(p.people, r.person.id).role = x.role; });
    toast(`Added ${x.name} to ${a.name}.`);
  },
  setRole(personId: string, role: Role | undefined) { set((p) => { find(p.people, personId).role = role; }); demoPost({ action: "patch", id: personId, role: role ?? null }).catch(() => {}); },
  setDnc(personId: string, on: boolean) {
    set((p) => {
      const who = find(p.people, personId); who.dnc = on || undefined;
      if (on) for (const d of p.drafts) if (d.personId === personId && ["writing", "waiting_claude", "review"].includes(d.state)) { d.state = "skipped"; d.skipped = "Do not contact"; settleTouch(p, { draftId: d.id }, "skipped", "Do not contact"); }
    });
    demoPost({ action: "patch", id: personId, dnc: on }).catch(() => {});
  },
  markLeft(personId: string, left = true) { set((p) => { find(p.people, personId).left = left || undefined; }); demoPost({ action: "patch", id: personId, left }).catch(() => {}); },

  /** Drafts and tasks. Every first touch is a draft someone approves. */
  draftEmail(accountId: string, personId: string): string {
    let id = "";
    set((p) => { const a = find(p.accounts, accountId); const who = find(p.people, personId); const d = startDraft(p, a, who, who.pastChampion ? "champion" : "pricing"); id = d.id; });
    return id;
  },
  writeNow(id: string) { set((p) => { const d = find(p.drafts, id); if (d.state === "waiting_claude" && claudeOn()) { d.state = "writing"; p.jobs.push({ kind: "draft", id, due: now() + 2000 }); } }); },
  editDraft(id: string, patch: Partial<Pick<Draft, "subject" | "body">>) { set((p) => { Object.assign(find(p.drafts, id), patch); }); },
  /** Approve and send from the customer's own mailbox. */
  approveSend(id: string, box: string) {
    set((p) => {
      const d = find(p.drafts, id); if (d.state !== "review" || draftChecks(d).length) return;
      d.state = "sent"; d.sentAt = nowIso(); d.body = fill(d.body);
      const who = personOf(p, d.personId);
      p.runs.unshift({ id: uid(), playId: d.playId ?? (d.programId ? "program" : ""), accountId: d.accountId, personId: d.personId, status: "sent", note: `Sent to ${who?.name} from ${box}`, at: nowIso() });
      settleTouch(p, { draftId: d.id }, "sent");
    });
    toast(`Sent from ${box}. If they reply, every play and program touch stops for them.`);
  },
  skipDraft(id: string) { set((p) => { const d = find(p.drafts, id); d.state = "skipped"; d.skipped = "Skipped by you"; settleTouch(p, { draftId: id }, "skipped", "Skipped in Review"); }); },
  doneTask(id: string) { set((p) => { const t = find(p.tasks, id); t.done = nowIso(); const who = personOf(p, t.personId); if (who && (t.kind === "connect" || t.kind === "linkedin")) who.connected = true; settleTouch(p, { taskId: id }, "done"); }); },
  connectTask(accountId: string, personId: string) {
    set((p) => { const who = find(p.people, personId); if (p.tasks.some((t) => t.personId === personId && !t.done)) return; p.tasks.unshift({ id: uid(), accountId, personId, kind: "connect", text: `Connect on LinkedIn with ${who.name}`, createdAt: nowIso() }); });
    toast("Task added for the owner.");
  },

  /** 1:1 programs: pick a template, the agent fills the plan, a person approves it, touches run on their dates. */
  startProgram(accountId: string, template: TemplateKey): string {
    const id = uid();
    set((p) => {
      const a = find(p.accounts, accountId);
      if (!a.tier) { a.tier = 1; a.pickedAt = nowIso(); }
      for (const x of p.programs) if (x.accountId === accountId && (x.state === "draft" || x.state === "writing")) x.state = "ended";
      p.programs.push({ id, accountId, template, state: "writing", goal: "", pain: "", exit: [], weeks: 8, owner: a.owner, startAt: nowIso(), createdAt: nowIso(), touches: [] });
      p.jobs.push({ kind: "plan", id, due: now() + 1500 });
    });
    return id;
  },
  approveProgram(id: string) {
    set((p) => {
      const x = find(p.programs, id); if (x.state !== "draft") return;
      const start = nowIso();
      x.state = "approved"; x.approvedAt = start;
      // Dates move with the start, except touches someone dated by hand.
      for (const t of x.touches) if (!t.edited) t.due = touchDate(start, t.week, t.day);
      x.startAt = start;
    });
    const x = find(abmSnapshot().programs, id);
    toast(`Plan approved. Emails go to Review as drafts; the rest are dated tasks for ${x.owner}.`, "/outbound/review");
  },
  editTouch(programId: string, touchId: string, patch: Partial<Pick<Touch, "due" | "personId" | "channel" | "owner" | "title">>) {
    set((p) => {
      const t = find(find(p.programs, programId).touches, touchId);
      if (patch.personId !== undefined) { const who = personOf(p, patch.personId); if (who?.role) t.role = who.role; }
      Object.assign(t, patch, { edited: true });
      if (t.status === "blocked") { t.status = "planned"; t.note = undefined; }
    });
  },
  skipTouch(programId: string, touchId: string, skip = true) { set((p) => { const t = find(find(p.programs, programId).touches, touchId); if (skip && (t.status === "planned" || t.status === "blocked")) { t.status = "skipped"; t.note = "Skipped by you"; } else if (!skip && (t.status === "skipped" || t.status === "blocked")) { t.status = "planned"; t.note = undefined; } }); },
  addTouch(programId: string, t: { channel: Channel; personId?: string; due: string; title: string; owner: string }) {
    set((p) => {
      const x = find(p.programs, programId); const who = personOf(p, t.personId);
      const wk = Math.max(0, Math.floor((new Date(t.due).getTime() - new Date(x.startAt).getTime()) / (7 * DAY)));
      x.touches.push({ id: uid(), week: wk, day: 0, channel: t.channel, personId: t.personId, role: who?.role, title: t.title, brief: "Added by you", owner: t.owner, due: t.due, status: "planned", edited: true });
      x.touches.sort((a, b) => a.due.localeCompare(b.due));
    });
  },
  pauseProgram(id: string, on = true) { set((p) => { const x = find(p.programs, id); if (on && x.state === "approved") x.state = "paused"; else if (!on && x.state === "paused") x.state = "approved"; }); },
  checkDone(id: string) { set((p) => { find(p.programs, id).checkDone = true; }); },
  /** End a program: hand to the deal, drop to tier 2, or stop. Planned touches and waiting drafts are skipped. */
  endProgram(id: string, outcome: ExitOutcome) {
    let name = "";
    set((p) => {
      const x = find(p.programs, id); const a = find(p.accounts, x.accountId); name = a.name;
      x.state = "ended"; x.endedAt = nowIso(); x.outcome = outcome;
      for (const t of x.touches) if (["planned", "blocked", "drafted", "task"].includes(t.status)) { t.status = "skipped"; t.note = "Program ended"; }
      for (const d of p.drafts) if (d.programId === id && ["writing", "waiting_claude", "review"].includes(d.state)) { d.state = "skipped"; d.skipped = "Program ended"; }
      for (const t of p.tasks) if (t.programId === id && !t.done) t.done = nowIso();
      if (outcome === "deal") a.openDeal ??= { amount: 0, stage: "Handed to sales", since: nowIso() };
      if (outcome === "tier2") a.tier = 2;
      if (outcome === "stop") a.tier = 3;
    });
    toast(outcome === "deal" ? `${name} handed to the deal.` : outcome === "tier2" ? `${name} moved to tier 2.` : `Program for ${name} stopped.`);
  },
  /** Research refreshes itself (demo: a second and a half). */
  refreshResearch(accountId: string) { if (abmSnapshot().jobs.some((j) => j.kind === "research" && j.accountId === accountId)) return; set((p) => { p.jobs.push({ kind: "research", accountId, due: now() + 1500 }); }); },

  /** Plays. */
  togglePlay(id: string) { set((p) => { const x = find(p.plays, id); x.on = !x.on; }); },

  /** Pages through the tag. */
  newPage(scope: PageVersion["scope"], key: string, label: string): string {
    let id = "";
    set((p) => { id = makePage(p, scope, key, label).id; });
    return id;
  },
  editPage(id: string, patch: Partial<Pick<PageVersion, "h1" | "sub" | "cta" | "logos">>) { set((p) => { const v = find(p.pages, id); Object.assign(v, patch); if (v.state === "live") v.state = "review"; v.updatedAt = nowIso(); }); },
  approvePage(id: string) { set((p) => { const v = find(p.pages, id); if (v.state === "review" && p.tag.seenAt) { v.state = "live"; v.updatedAt = nowIso(); } }); toast("Live through the tag. Everyone else sees your page as it is."); },
  pausePage(id: string) { set((p) => { const v = find(p.pages, id); v.state = v.state === "paused" ? "review" : "paused"; }); },

  /** Ads per account: 1:1 at 300+ members, else the 1:few cluster; drafts, approve to launch. */
  startOneToOne(accountId: string): string | null {
    let id: string | null = null;
    set((p) => { const a = accOf(p, accountId); if (a && accountReach(p, a) >= MIN_AUDIENCE) id = startOne(p, a).id; });
    if (id) toast("Draft 1:1 campaign ready. Check it and approve to launch.", `/outbound/ads/${id}`);
    return id;
  },
  addToCluster(accountIds: string[]): string[] {
    let ids: string[] = [];
    set((p) => { ids = addCluster(p, accountIds.map((x) => accOf(p, x)).filter((a): a is Account => !!a && !!a.tier)).map((c) => c.id); });
    return ids;
  },
  applyAds(picks: { accountId: string; mode: "one" | "cluster" }[]): { id: string; name: string; kind: "one" | "cluster" }[] {
    const made: { id: string; name: string; kind: "one" | "cluster" }[] = [];
    set((p) => {
      const rest: Account[] = [];
      for (const k of picks) {
        const a = accOf(p, k.accountId); if (!a?.tier) continue;
        if (k.mode === "one" && accountReach(p, a) >= MIN_AUDIENCE) { const c = startOne(p, a); if (!made.some((m) => m.id === c.id)) made.push({ id: c.id, name: c.name, kind: "one" }); }
        else rest.push(a);
      }
      for (const c of addCluster(p, rest)) if (!made.some((m) => m.id === c.id)) made.push({ id: c.id, name: c.name, kind: "cluster" });
    });
    if (made.length) toast(`${made.length} campaign draft${made.length === 1 ? "" : "s"} ready in Ads. Approve each to launch.`, "/outbound/ads");
    return made;
  },
  /** Make the campaign's creative a Thought Leader Ad (the founder's post), for small accounts. */
  useThoughtLeader(campaignId: string, postId: string, label: string) { set((p) => { const c = find(p.campaigns, campaignId); c.creative = { kind: "tla", postId, label }; if (c.state === "approved") c.state = "draft"; }); },

  /** Page versions per account: tier 1 its own, tier 2 its industry's, tier 3 its tier's. */
  pagesFor(accountIds: string[]): { made: number; existing: number; firstId: string | null } {
    let made = 0, existing = 0; let firstId: string | null = null;
    set((p) => { for (const id of accountIds) { const a = accOf(p, id); if (!a?.tier) continue; const r = pageForAccount(p, a); firstId ??= r.id; if (r.created) made++; else existing++; } });
    return { made, existing, firstId };
  },

  /** The rep's one-pager and business case, drafted on their Claude. */
  newAsset(accountId: string, kind: AssetKind): string {
    let id = abmSnapshot().assets.find((x) => x.accountId === accountId && x.kind === kind)?.id ?? "";
    if (id) return id;
    id = uid();
    set((p) => { const a = accOf(p, accountId); p.assets.push({ id, accountId, kind, title: `${kind === "onepager" ? "One-pager" : "Business case"} · ${a?.name ?? ""}`, blocks: [], state: claudeOn() ? "writing" : "waiting_claude", updatedAt: nowIso() }); if (claudeOn()) p.jobs.push({ kind: "asset", id, due: now() + 2000 }); });
    return id;
  },
  editAsset(id: string, blockId: string, text: string) { set((p) => { const x = find(p.assets, id); const b = x.blocks.find((y) => y.id === blockId); if (b && !b.source) b.text = text; if (b?.kind === "h1") x.title = text; x.state = "review"; x.updatedAt = nowIso(); }); },
  nameCompetitorOk(id: string) { set((p) => { find(p.assets, id).competitorOk = true; }); },
  approveAsset(id: string) { set((p) => { const x = find(p.assets, id); if (x.state === "review" && !assetChecks(x).some((c) => c.level === "red")) { x.state = "approved"; x.updatedAt = nowIso(); } }); toast("Approved. Download it for the rep to send."); },
  redraftAsset(id: string) { set((p) => { const x = find(p.assets, id); x.state = claudeOn() ? "writing" : "waiting_claude"; if (claudeOn()) p.jobs.push({ kind: "asset", id, due: now() + 2000 }); }); },

  /** Ads: one campaign per tier. */
  editCampaign(id: string, patch: Partial<Pick<Campaign, "companies" | "titles" | "seniority" | "creative" | "daily" | "cap">>) { set((p) => { const c = find(p.campaigns, id); Object.assign(c, patch); if (c.state === "approved") c.state = "draft"; }); },
  approveCampaign(id: string) { set((p) => { find(p.campaigns, id).state = "approved"; }); },
  launch(id: string) {
    set((p) => { const c = find(p.campaigns, id); if (c.state !== "approved" || !p.settings.linkedin) return; c.state = "live"; c.launchedAt = nowIso(); c.results = c.companies.map((accountId) => ({ accountId, impressions: 0, clicks: 0, engaged: false })); });
    toast("Launched on LinkedIn. Results per company arrive 12–24 h later.");
  },
  pauseCampaign(id: string) { set((p) => { const c = find(p.campaigns, id); c.state = c.state === "paused" ? "live" : "paused"; }); },

  /** Website tag and the customer's own visitor identification. */
  checkTag() { set((p) => { p.tag.checking = true; p.jobs.push({ kind: "check", due: now() + 1500 }); }); },
  connectProvider(name: string, via: Provider["via"]) { set((p) => { p.tag.provider = { name, via, at: nowIso() }; }); toast(`${name} connected. Companies it identifies show here and score your accounts.`); },
  disconnectProvider() { set((p) => { p.tag.provider = null; }); },

  /** Settings. */
  editSettings(patch: Partial<AbmSettings>) { set((p) => { p.settings = { ...p.settings, ...patch }; }); },
  connectLinkedIn(on: boolean) { set((p) => { p.settings.linkedin = on ? { account: `${helpers.state().context?.company ?? "Your company"} · ad account`, at: nowIso() } : null; }); },

  /** Demo only: new signals arrive (and the plays fire), a reply comes in, a week passes for programs. */
  demoSignals() {
    set((p) => { const fresh = NEW_SIGNALS(p.accounts, p.people); p.signals.unshift(...fresh); for (const s of fresh) { fire(p, s); const a = accOf(p, s.accountId); if (a) a.lastActivity = s.at; } });
    toast("New signals came in. Plays ran; drafts go to Review.", "/outbound/review");
  },
  demoReply() {
    let name = "";
    set((p) => {
      const d = p.drafts.find((x) => x.state === "sent" && !personOf(p, x.personId)?.replied); if (!d) return;
      const who = find(p.people, d.personId); who.replied = nowIso(); name = who.name;
      p.signals.unshift({ id: uid(), accountId: d.accountId, personId: who.id, kind: "email", text: `${who.name} replied to your email`, at: nowIso() });
      for (const x of p.drafts) if (x.personId === who.id && ["writing", "waiting_claude", "review"].includes(x.state)) { x.state = "skipped"; x.skipped = "They replied"; settleTouch(p, { draftId: x.id }, "skipped", "They replied"); }
      for (const x of p.programs) for (const t of x.touches) if (t.personId === who.id && t.status === "planned") { t.status = "skipped"; t.note = "They replied"; }
      p.runs.unshift({ id: uid(), playId: d.playId ?? "", accountId: d.accountId, personId: who.id, status: "stopped", note: `${who.name} replied: plays and program touches stopped for them`, at: nowIso() });
    });
    toast(name ? `${name} replied. Every play and program touch stopped for them.` : "Approve and send a draft first.");
  },
  demoWeek() {
    set((p) => { for (const x of p.programs.filter((y) => y.state !== "ended")) { const back = (d: string) => new Date(new Date(d).getTime() - 7 * DAY).toISOString(); x.startAt = back(x.startAt); for (const t of x.touches) t.due = back(t.due); } });
    toast("A week passed for every program.");
  },
};
