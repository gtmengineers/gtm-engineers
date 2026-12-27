// Actions for the workspace: toasts, competitor watch, sharing and repurposing, outreach, the team and invites, Home,
// the Company Brain and Brand › Knowledge.
import { isLive } from "../mode";
import { uid } from "../uid";
import type { Access, AgentId, InviteLink, RoleCard, Member, Repurpose, RepurposeKind, State, WatchSettings } from "../types";
import { now, store, today } from "./state";
import { REPURPOSE_LABEL, findPage, pageLog, repurposeDrafts, repurposeOne, usedIn } from "./page-kit";
import { WATCH_DEFAULTS } from "./competitors";
import { ensureJob } from "./live-jobs";

export const workspaceActions = {
  /** "New Search" on or off for this workspace. */
  setNewSearch(on: boolean) { store.set((s) => { s.newSearch = on; }); },
  clearToast() { store.set((s) => { s.toast = undefined; }); },
  /** A short confirmation from any page. */
  notify(text: string, href?: string) { store.set((s) => { s.toast = { at: now(), text, href }; }); },
  /** Competitor watching: frequency per source, alerts, dismissing a change. */
  setWatch(patch: Partial<WatchSettings>) { store.set((s) => { s.watch = { ...WATCH_DEFAULTS, ...s.watch, ...patch }; }); },
  dismissChange(id: string) { store.set((s) => { const w = { ...WATCH_DEFAULTS, ...s.watch }; s.watch = { ...w, dismissed: [...w.dismissed, id] }; }); },
  undismissChange(id: string) { store.set((s) => { const w = { ...WATCH_DEFAULTS, ...s.watch }; s.watch = { ...w, dismissed: w.dismissed.filter((x) => x !== id) }; }); },
  /** "Share it": the Social and Email agents draft a LinkedIn post and a newsletter item from a published page. */
  shareIt(pageId: string) {
    store.set((s) => {
      const p = findPage(s, pageId); s.shares ??= [];
      if (s.shares.some((x) => x.pageId === pageId)) return;
      const t = p.outline?.title ?? p.keyword; const url = p.publish?.liveUrl ?? "";
      const facts = (s.context?.productFacts ?? []).filter((f) => !/NOT/.test(f)).slice(0, 2).map((f) => f.toLowerCase());
      s.shares.push({ id: uid(), agent: "Social", pageId, title: `LinkedIn post: ${t}`, state: "draft", at: today(), facts: usedIn(s, "social"), text: `New on our site: ${t}.\n\nThe short version for small teams: ${facts.join(", and it ")}.\n\nRead it here: ${url}` });
      s.shares.push({ id: uid(), agent: "Email", pageId, title: `Newsletter item: ${t}`, state: "draft", at: today(), facts: usedIn(s, "newsletter"), text: `This month: ${t}. ${p.outline?.meta ?? ""} Read it: ${url}` });
      s.toast = { at: now(), href: "/board", text: "LinkedIn and Newsletter drafted a post and an item from it. Review them on the Board; nothing is posted without you." };
    });
  },
  /** PR & Media's "Share it": coverage you earned becomes a LinkedIn post draft and a newsletter item draft. */
  shareCoverage(c: { key: string; title: string; outlet: string; url: string }) {
    store.set((s) => {
      s.shares ??= [];
      if (s.shares.some((x) => x.pageId === c.key)) return;
      s.shares.push({ id: uid(), agent: "Social", pageId: c.key, title: `LinkedIn post: ${c.outlet} coverage`, state: "draft", at: today(), facts: usedIn(s, "social"), text: `${c.outlet} wrote about us: "${c.title}".\n\nThanks for the conversation.\n\nRead it: ${c.url}` });
      s.shares.push({ id: uid(), agent: "Email", pageId: c.key, title: `Newsletter item: ${c.outlet} coverage`, state: "draft", at: today(), facts: usedIn(s, "newsletter"), text: `In the news: ${c.outlet}, "${c.title}". Read it: ${c.url}` });
      s.toast = { at: now(), href: "/board", text: "LinkedIn and Newsletter drafted a post and an item from it. Review them on the Board; nothing is posted without you." };
    });
  },
  /** Repurpose: edit a draft, or mark it sent to LinkedIn drafts / copied. */
  editRepurpose(pageId: string, kind: RepurposeKind, text: string) { store.set((s) => { const r = findPage(s, pageId).repurpose?.find((x) => x.kind === kind); if (r) r.text = text; }); },
  markRepurpose(pageId: string, kind: RepurposeKind, state: Repurpose["state"], postId?: string, href?: string, where?: string) { store.set((s) => { const p = findPage(s, pageId); const r = p.repurpose?.find((x) => x.kind === kind); if (r) { r.state = state; if (postId) r.postId = postId; if (href) r.href = href; pageLog(p, `${REPURPOSE_LABEL[kind]}: ${state === "sent" ? `sent to ${where ?? "LinkedIn drafts"}` : state === "copied" ? "copied" : "back to draft"}`); } }); },
  /** Live: what the customer's AI wrote for one format, or why it couldn't. */
  setRepurpose(pageId: string, kind: RepurposeKind, v: Partial<Repurpose>) { store.set((s) => { const r = findPage(s, pageId).repurpose?.find((x) => x.kind === kind); if (r) Object.assign(r, v); }); },
  /** Turn it into one more format, or take one off. */
  addRepurpose(pageId: string, kind: RepurposeKind) { store.set((s) => { const p = findPage(s, pageId); p.repurpose ??= []; if (!p.repurpose.some((x) => x.kind === kind)) p.repurpose.push(repurposeOne(p, kind, s.context?.site, 1200)); }); },
  removeRepurpose(pageId: string, kind: RepurposeKind) { store.set((s) => { const p = findPage(s, pageId); p.repurpose = (p.repurpose ?? []).filter((x) => x.kind !== kind || x.state === "sent"); }); },
  remakeRepurpose(pageId: string, kind: RepurposeKind) { store.set((s) => { const p = findPage(s, pageId); p.repurpose = (p.repurpose ?? []).map((x) => (x.kind === kind ? repurposeOne(p, kind, s.context?.site, 1200) : x)); }); },
  /** For pages approved before repurpose existed. */
  startRepurpose(pageId: string) { store.set((s) => { const p = findPage(s, pageId); if (!p.repurpose?.length) p.repurpose = repurposeDrafts(p, s.context?.site); }); },
  editShare(id: string, text: string) { store.set((s) => { const x = s.shares?.find((y) => y.id === id); if (x) x.text = text; }); },
  markShared(id: string) { store.set((s) => { const x = s.shares?.find((y) => y.id === id); if (x) { x.state = "done"; x.at = today(); } }); },
  markDone(id: string) { store.set((s) => { const p = findPage(s, id); p.done = !p.done; }); },
  draftOutreach(domain: string, brand: string, o: { page?: string; from?: "search" | "pr"; again?: boolean } = {}) {
    store.set((s) => {
      s.outreach ??= [];
      // Live: the customer's own AI writes it from their company profile, as a Search job. A failed try can
      // be asked again. Demo keeps its sample email below.
      if (isLive()) {
        const had = s.outreach.find((x) => x.domain === domain);
        // "Write it again" (or a different page to point to) asks again; a draft that's there otherwise stays.
        if (had && had.state !== "writing" && !had.error && !o.again && (o.page ?? had.page) === had.page) return;
        if (had?.state === "sent" && !o.again) return;
        if (!s.context) return;
        const page = o.page ?? had?.page;
        s.outreach = s.outreach.filter((x) => x.domain !== domain);
        s.outreach.push({ domain, brand, state: "writing", at: today(), subject: "", body: "", ...(page ? { page } : {}), from: o.from ?? had?.from ?? "search" });
        const ctx = s.context, rules = s.rules;
        ensureJob(s, "outreach", domain, () => ({ domain, brand, context: ctx, rules, ...(page ? { page } : {}) }));
        return;
      }
      if (s.outreach.some((o) => o.domain === domain)) return;
      const c = s.context; const company = c?.company ?? "us";
      s.outreach.push({ domain, state: "draft", at: today(), facts: usedIn(s, "search"), subject: `${company} for your list of contract tools`, body: `Hi,\n\nI saw ${domain} covers contract management tools for small teams, including ${brand}. ${company} is built for ${c?.buyers?.toLowerCase() ?? "small teams"}: ${(c?.productFacts ?? []).filter((f) => !/NOT/.test(f)).slice(0, 3).map((f) => f.toLowerCase()).join("; ")}.\n\nWould you consider adding ${company} next time you update the page? Happy to send anything you need.\n\nThanks,\n[Your name]` });
    });
  },
  editOutreach(domain: string, body: string) { store.set((s) => { const o = s.outreach?.find((x) => x.domain === domain); if (o) o.body = body; }); },
  markOutreachSent(domain: string) { store.set((s) => { const o = s.outreach?.find((x) => x.domain === domain); if (o) { o.state = "sent"; o.at = today(); o.sentAt = new Date().toISOString(); } }); },
  /** Undo "Mark as sent". */
  unmarkOutreachSent(domain: string) { store.set((s) => { const o = s.outreach?.find((x) => x.domain === domain); if (o && o.state === "sent") { o.state = "draft"; o.sentAt = undefined; } }); },
  /** Not this site: the draft goes (it can be drafted again from the list). */
  dropOutreach(domain: string) { store.set((s) => { s.outreach = (s.outreach ?? []).filter((x) => x.domain !== domain || x.state === "sent"); }); },
  invite(email: string, role: "Admin" | "Member", access?: Member["access"]) { store.set((s) => { s.members ??= [{ email: "you", role: "Owner", state: "active" }]; if (!s.members.some((m) => m.email === email)) s.members.push({ email, role, state: "invited", access: role === "Member" ? access ?? { search: "edit" } : undefined }); }); },
  setRole(email: string, role: "Admin" | "Member") { store.set((s) => { const m = s.members?.find((x) => x.email === email); if (m && m.role !== "Owner") { m.role = role; if (role === "Member") m.access ??= { search: "edit" }; } }); },
  setAccess(email: string, agent: AgentId, level: Access) { store.set((s) => { const m = s.members?.find((x) => x.email === email); if (m && m.role === "Member") m.access = { ...(m.access ?? {}), [agent]: level }; }); },
  /** Invites. Email is the fallback; a link or the company domain needs no email. */
  inviteCard(email: string, card: RoleCard, access?: Member["access"], name?: string) { store.set((s) => { s.members ??= [{ email: "you", role: "Owner", state: "active" }]; if (s.members.some((m) => m.email === email)) return; s.members.push({ email, ...(name ? { name } : {}), role: card === "admin" ? "Admin" : "Member", card, state: "invited", invitedAt: new Date().toISOString(), access: card === "admin" ? undefined : access }); }); },
  cancelInvite(email: string) { store.set((s) => { s.members = (s.members ?? []).filter((m) => !(m.email === email && m.state === "invited")); }); },
  resendInvite(email: string) { store.set((s) => { const m = s.members?.find((x) => x.email === email); if (m) m.invitedAt = new Date().toISOString(); }); },
  addInviteLink(l: InviteLink) { store.set((s) => { s.inviteLinks = [...(s.inviteLinks ?? []).filter((x) => !x.revoked && x.expiresAt > Date.now()), l]; }); },
  revokeInviteLink(id: string) { store.set((s) => { const l = s.inviteLinks?.find((x) => x.id === id); if (l) l.revoked = true; }); },
  acceptInviteLink(id: string, email: string, name: string) { store.set((s) => { const l = s.inviteLinks?.find((x) => x.id === id); if (!l || l.revoked || l.expiresAt < Date.now() || l.usedBy) return; l.usedBy = email; s.members ??= [{ email: "you", role: "Owner", state: "active" }]; if (!s.members.some((m) => m.email === email)) s.members.push({ email, name, role: l.card === "admin" ? "Admin" : "Member", card: l.card, state: "active", access: l.access, lastActive: "just now" }); }); },
  setDomainJoin(on: boolean, domain: string) { store.set((s) => { s.domainJoin = { on, domain }; }); },
  setMemberCard(email: string, card: RoleCard, access?: Member["access"]) { store.set((s) => { const m = s.members?.find((x) => x.email === email); if (!m || m.role === "Owner") return; m.card = card; m.role = card === "admin" ? "Admin" : "Member"; m.access = card === "admin" ? undefined : access; }); },
  setViewAs(email?: string) { store.set((s) => { s.viewAs = email || undefined; }); },
  setHome(patch: Partial<NonNullable<State["home"]>>) { store.set((s) => { s.home = { ...(s.home ?? {}), ...patch }; }); },
  assignCard(cardId: string, email: string) { store.set((s) => { s.assignees = { ...(s.assignees ?? {}), [cardId]: email }; }); },
  /** Record a visit to a landing (demo clock, so it lines up with competitor changes). */
  markSeen(section: "home" | "search" | "watch" | "watchIntro") { store.set((s) => { s.seen = { ...(s.seen ?? {}), [section]: Date.now() + (s.dayOffset ?? 0) * 86_400_000 }; }); },
  /** Demo: show every first-visit landing again. */
  replayIntro() { store.set((s) => { s.seen = {}; }); },
  // ---- Company Brain. You always win: pinning or editing marks a memory as yours; nothing changes it on its own.
  brainSeed(b: import("../brain").BrainState) { store.set((s) => { if (!s.brain) s.brain = b; }); },
  brainPin(id: string) { store.set((s) => { const m = s.brain?.mems.find((x) => x.id === id); if (m) m.pinned = !m.pinned; }); },
  brainEdit(id: string, text: string) { store.set((s) => { const m = s.brain?.mems.find((x) => x.id === id); if (m && text.trim() && text !== m.text) { m.text = text.trim(); m.user_edited = true; m.origin = "you"; } }); },
  brainDelete(id: string) { store.set((s) => { if (!s.brain) return; const m = s.brain.mems.find((x) => x.id === id); if (!m) return; s.brain.mems = s.brain.mems.filter((x) => x.id !== id); s.brain.removed = { m, at: now() }; }); },
  brainUndoDelete() { store.set((s) => { if (s.brain?.removed) { s.brain.mems.push(s.brain.removed.m); s.brain.removed = undefined; } }); },
  /** Needs a look: Keep an agent-learned fact, mark a replaced fact seen, or add your own fact to a section. */
  brainOk(id: string) { store.set((s) => { const m = s.brain?.mems.find((x) => x.id === id); if (m) { m.review = undefined; m.pending = undefined; } }); },
  /** Edit then Keep a suggestion. Your words make it yours; agents read it from then on. */
  brainKeepEdited(id: string, text: string) { store.set((s) => { const m = s.brain?.mems.find((x) => x.id === id); if (!m || !text.trim()) return; if (text.trim() !== m.text) { m.text = text.trim(); m.user_edited = true; m.origin = "you"; } m.review = undefined; m.pending = undefined; }); },
  /** The facts a draft leans on, for its "Used N facts" link. Seeds the Brain first when nobody has opened
   * Company › Knowledge yet, so the draft and the sheet agree. Only facts in the agent's prompt (never a suggestion).
   * Demo stand-in for the writer's "Used: [...]" line (usedFromReply); live drafts record it where their writer runs.
   */
  brainUsed(agent: import("../brain").BrainAgent, tone?: string): string[] | undefined {
    if (isLive()) return undefined;
    let ids: string[] | undefined;
    store.set((s) => { ids = usedIn(s, agent, tone); });
    return ids;
  },
  brainSeen(id: string) { store.set((s) => { const m = s.brain?.mems.find((x) => x.id === id); if (m) m.seen = true; }); },
  brainAdd(m: import("../brain").Memory) { store.set((s) => { if (s.brain && m.text.trim()) s.brain.mems.push({ ...m, text: m.text.trim() }); }); },
  brainKeepConflict(id: string) { store.set((s) => { const m = s.brain?.mems.find((x) => x.id === id); if (m) m.conflict = undefined; }); },
  /** History: put a replaced fact back and retire the one that replaced it. */
  brainUndoReplace(oldId: string) { store.set((s) => { const ms = s.brain?.mems ?? []; const old = ms.find((x) => x.id === oldId); const nu = ms.find((x) => x.supersedes === oldId && x.status !== "outdated"); if (!old) return; old.status = "active"; old.valid_to = undefined; if (nu) { nu.status = "outdated"; nu.valid_to = today(); nu.supersedes = undefined; old.supersedes = nu.id; } }); },
  // ---- Brand › Knowledge. Each read source adds its facts to the Brain (knowSync); removing it takes them out, with Undo.
  knowSeed(list: import("../brain").KnowSource[]) { store.set((s) => { if (!s.knowledge) s.knowledge = list; }); },
  knowAdd(k: import("../brain").KnowSource) { store.set((s) => { s.knowledge = [k, ...(s.knowledge ?? [])]; }); },
  knowKind(id: string, kind: import("../brain").KnowKind) { store.set((s) => { const k = s.knowledge?.find((x) => x.id === id); if (k) k.kind = kind; }); },
  knowRemove(id: string) { store.set((s) => { const k = s.knowledge?.find((x) => x.id === id); if (!k) return; s.knowledge = s.knowledge!.filter((x) => x.id !== id); s.knowRemoved = { k, at: now() }; if (s.brain) s.brain.mems = s.brain.mems.filter((m) => m.sourceId !== id); }); },
  knowUndo() { store.set((s) => { if (!s.knowRemoved) return; s.knowledge = [s.knowRemoved.k, ...(s.knowledge ?? [])]; s.knowRemoved = undefined; }); },
  /** Adds the facts of every source that has finished reading to the Brain (once each), and drops facts whose source is gone. */
  knowSync(memsFor: (k: import("../brain").KnowSource) => import("../brain").Memory[]) {
    const s0 = store.get(); if (!s0.brain) return;
    const ready = (s0.knowledge ?? []).filter((k) => k.readyAt <= Date.now());
    const ids = new Set((s0.knowledge ?? []).map((k) => k.id));
    const have = new Set(s0.brain.mems.filter((m) => m.sourceId).map((m) => m.sourceId));
    const missing = ready.filter((k) => !have.has(k.id));
    const stale = s0.brain.mems.some((m) => m.sourceId && !ids.has(m.sourceId));
    if (!missing.length && !stale) return;
    store.set((s) => { if (!s.brain) return; s.brain.mems = s.brain.mems.filter((m) => !m.sourceId || ids.has(m.sourceId)); missing.forEach((k) => s.brain!.mems.unshift(...memsFor(k))); });
  },
  removeMember(email: string) { store.set((s) => { s.members = (s.members ?? []).filter((m) => m.email !== email || m.role === "Owner"); if (s.viewAs === email) s.viewAs = undefined; }); },
};
