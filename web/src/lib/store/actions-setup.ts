// Actions, A. Setup: the site read, onboarding, connections, competitors, prompts, pace.
import { initialSteps, type SiteChange, type SiteResult, type SiteStep } from "../site-read";
import { isLive } from "../mode";
import { demoCompetitors, demoContext, demoMembers, demoPrompts } from "../demo-lazy";
import { uid } from "../uid";
import type { Onboard, PublishTarget, State } from "../types";
import { now, store } from "./state";
import { redate } from "./page-kit";
import { COUNTRY_NAMES, GUESS_COUNTRY, languageOf } from "../countries";
import { COMPETITOR_ASK, COMPETITOR_ASK_LINE, COMPETITOR_LIMIT } from "./competitors";

/** The country and language a new workspace starts with: said as our guess when nothing names the country. */
const firstMarket = (m?: { country?: string; language?: string; guessed?: boolean }) => {
  const country = m?.country || GUESS_COUNTRY;
  return { country, language: m?.language ?? (languageOf(country) || "English"), ...(!m?.country || m.guessed ? { countryGuessed: true } : {}) };
};

/** A site read as the workspace's context. Missing parts stay empty and editable. */
function siteContext(domain: string, r: SiteResult): NonNullable<State["context"]> {
  if (r.demo && !isLive()) { const c = { ...demoContext(domain), pitch: r.pitch ?? "" }; return r.market ? { ...c, country: r.market.country, language: r.market.language } : c; }
  return {
    site: domain, company: r.company ?? domain.split(".")[0]!.replace(/^./, (c) => c.toUpperCase()), pitch: r.pitch ?? "",
    offerings: (r.offerings ?? []).map((o) => o.name), buyers: r.buyers ?? "", ...firstMarket(r.market), sellerType: "product",
    voice: r.tone ?? "", productFacts: (r.proof ?? []).map((p) => p.text),
  };
}

export const setupActions = {
  reset: () => store.reset(),

  // A. Setup
  startWithWebsite(url: string, managed?: boolean) {
    // The site is read in the background: the next screen shows what's found as it arrives.
    // The read runs on our server through treg; lib/site-read-client.ts follows it and fills this in.
    store.set((s) => { s.readingSite = true; s.context = null; s.setup = managed ? "review" : "agents"; s.onboard = { ...(s.onboard ?? {}), managed: managed || s.onboard?.managed }; s.siteRead = { domain: url, steps: initialSteps(), status: "running" }; });
  },
  /** Read again from where you are (after adding money): same as above, without moving the setup step. */
  rereadSite(url: string) { store.set((s) => { s.readingSite = true; s.siteRead = { domain: url, steps: initialSteps(), status: "running" }; }); },
  /** The server can't be reached: read with the in-browser demo instead, so onboarding still works offline. */
  siteReadOffline(url: string) { store.set((s) => { s.siteRead = undefined; s.pending.push({ kind: "readSite", due: now() + 2200, data: { url } }); }); },
  /** One poll of the read: steps, then each part as it lands. Fields you already edited are left alone. */
  applySiteRead(job: { id: string; domain: string; status: "running" | "done" | "failed"; steps: SiteStep[]; result: SiteResult; error?: string }) {
    store.set((s) => {
      const r = job.result; const sell = job.steps.find((x) => x.key === "sell")?.state; const comp = job.steps.find((x) => x.key === "competitors")?.state;
      s.siteRead = { ...(s.siteRead ?? {}), id: job.id, domain: job.domain, steps: job.steps, status: job.status, error: job.error, pages: r.pages?.length, demo: r.demo, market: r.market ?? s.siteRead?.market };
      if (!s.context && (sell === "done" || sell === "failed" || job.status !== "running")) {
        s.context = siteContext(job.domain, r);
        if (s.setup === "website") s.setup = "found";
      }
      if ((comp === "done" || comp === "failed" || job.status !== "running") && s.competitors.length === 0) s.competitors = (r.competitors ?? []).map((c) => ({ domain: c.domain, why: c.why, on: false }));   // off until they pick
      if (job.status !== "running") s.readingSite = false;
      s.members ??= [{ email: "you", role: "Owner", state: "active" }];
    });
  },
  /** The main market: set on "What we found"; it's also Search's default "Country to rank in". */
  setMarket(country: string, language?: string) {
    store.set((s) => {
      if (s.siteRead) s.siteRead.market = { ...(s.siteRead.market ?? { signals: [] }), country, language: language ?? s.siteRead.market?.language ?? "English", confidence: "high", signals: ["you chose it"], guessed: undefined } as NonNullable<typeof s.siteRead.market>;
      if (s.context) { s.context.country = country; delete s.context.countryGuessed; if (language) s.context.language = language; }
    });
  },
  /** Other countries the company sells in (competitor research covers each; the main market stays first). */
  setCompetitorMarket(m: string) { store.set((s) => { if (s.context) s.context.competitorMarket = m === s.context.country ? undefined : m; }); },
  setMarkets(markets: string[]) {
    store.set((s) => { if (s.context) s.context.markets = markets.filter((m, i, a) => m && m !== s.context!.country && a.indexOf(m) === i).slice(0, 4); });
  },
  /** Competitors for a new market: replaces the ones the read found, keeps the ones you added. */
  setSiteCompetitors(list: { domain: string; why: string }[]) {
    store.set((s) => { const mine = s.competitors.filter((c) => c.mine); s.competitors = [...list.filter((c) => !mine.some((m) => m.domain === c.domain)).map((c) => ({ domain: c.domain, why: c.why, on: s.competitors.find((x) => x.domain === c.domain)?.on ?? false })), ...mine]; });
  },
  /** A website re-read's result: Home shows it, and its facts go into the Brain. A fact from a changed page
   * replaces the old one from that page (the old one moves to History), except facts you pinned or edited, which only
   * get a "Conflicts with new data" note.
   */
  applySiteChange(c: SiteChange) {
    store.set((s) => {
      if ((s.siteChanges ?? []).some((x) => x.id === c.id)) return;
      s.siteChanges = [c, ...(s.siteChanges ?? [])].slice(0, 10);
      if (s.siteRead) s.siteRead.lastRereadAt = c.at;
      const day = c.at.slice(0, 10);
      const mems = [...(s.brain?.mems ?? [])];
      const fromPage = (url: string) => mems.filter((m) => m.origin === "website" && m.status !== "outdated" && m.evidence.some((e) => e.detail === url.replace(/^https?:\/\//, "")));
      for (const [i, f] of c.facts.entries()) {
        const old = fromPage(f.url);
        const owned = old.find((m) => m.pinned || m.user_edited);
        if (owned) { owned.conflict = `Your site now says: ${f.text}`; continue; }
        const replaced = old[0];
        if (replaced) { replaced.status = "outdated"; replaced.valid_to = day; }
        mems.unshift({ id: `site-${c.id}-${i}`, type: "fact", block: "company", scope: "all", text: f.text, status: "active", confidence: 0.8, valid_from: day, pinned: false, user_edited: false, origin: "website", evidence: [{ source: "Your website", count: 1, detail: f.url.replace(/^https?:\/\//, "") }], supersedes: replaced?.id });
      }
      s.brain = { ...(s.brain ?? {}), mems };
    });
  },
  dismissSiteChange(id: string) { store.set((s) => { s.siteChanges = (s.siteChanges ?? []).filter((c) => c.id !== id); }); },
  /** Website facts into the Brain's profile (origin "website", source "Your website" with the page). Pinned or edited ones stay. */
  brainFromSite(mems: import("../brain").Memory[]) {
    store.set((s) => { const keep = (s.brain?.mems ?? []).filter((m) => m.origin !== "website" || m.pinned || m.user_edited); s.brain = { ...(s.brain ?? {}), mems: [...mems, ...keep] }; });
  },
  setOnboard(patch: Partial<Onboard>) { store.set((s) => { s.onboard = { ...(s.onboard ?? {}), ...patch }; }); },
  setOnboardAnswer<K extends keyof NonNullable<Onboard["answers"]>>(agent: K, v: NonNullable<Onboard["answers"]>[K]) { store.set((s) => { s.onboard = { ...(s.onboard ?? {}), answers: { ...(s.onboard?.answers ?? {}), [agent]: v } }; }); },
  /** End of onboarding: goals feed Home's goal bar, Search's pace feeds the plan, reviewers get approve rights, and
   * Home opens on the first plan with no numbers until data exists.
   */
  /** A real company set up with the Chief of staff: Search's own copy of the company comes from it (site, name, pitch,
   *  buyers), so its screens don't ask again. Only when Search has none yet. */
  adoptCompany(c: { name: string; site: string; pitch: string; buyers: string; market?: string }) {
    store.set((s) => {
      if (s.context?.site || !c.site) return;
      const site = c.site.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
      s.context = { site, company: c.name || site, pitch: c.pitch, offerings: [], buyers: c.buyers, ...firstMarket({ country: COUNTRY_NAMES.find((x) => x.toLowerCase() === c.market?.trim().toLowerCase()) }), sellerType: "product", voice: "", productFacts: [] };
    });
  },
  finishOnboarding() {
    store.set((s) => {
      const o = s.onboard ?? {};
      s.home = { ...(s.home ?? {}), goal: o.goalKind ?? "pipeline", targets: { ...(s.home?.targets ?? {}), [o.goalKind ?? "pipeline"]: o.target ?? (o.goalKind === "meetings" ? 40 : 250000) }, preview: "none" };
      if (o.answers?.search?.pace) { s.cadence = o.answers.search.pace; redate(s); }
      // Live: the AI connection comes from their own machine, not onboarding; no demo competitors or prompts.
      if (o.ai && !isLive()) s.connections.claude = true;
      if (s.competitors.length === 0 && !isLive()) s.competitors = demoCompetitors();
      if (s.prompts.length === 0 && !isLive()) s.prompts = demoPrompts();
      for (const [agent, email] of Object.entries(o.reviewers ?? {})) {
        const m = s.members?.find((x) => x.email === email);
        if (m && m.role === "Member") m.access = { ...(m.access ?? {}), [agent]: "approve" };
      }
      // The demo needs people on the Board: if nobody was added in onboarding, bring in the demo team.
      if (!(s.members ?? []).some((m) => m.role !== "Owner") && !isLive()) s.members = demoMembers();
      s.onboard = { ...o, firstPlan: "open" };
      s.setup = "done";
      // Live: the keyword plan is a real job on the server; the content audit waits for Search Console.
      // The audit costs credits per page, so on live it waits for "Audit my pages": nothing paid runs unasked.
      // Only when Search & AI was picked (nothing runs for an agent not picked).
      // Older setups saved no pick and keep starting it.
      if (o.agents && !o.agents.includes("search")) return;
      // Live: the keyword plan is paid, so it waits for "Run your first keyword plan" with its price (it ran by
      // itself after setup). The demo runs its free stand-in.
      if (isLive()) return;
      else { s.discovery = "running"; s.discoveryStep = 0; s.discoveryAt = now(); s.audit = { state: "running", pages: [] }; s.pending.push({ kind: "audit", due: now() + 6000, data: {} }); }
    });
  },
  editContext(patch: Partial<NonNullable<State["context"]>>) { store.set((s) => { if (s.context) { Object.assign(s.context, patch); if ("country" in patch) delete s.context.countryGuessed; } }); },
  goSetup(step: State["setup"]) {
    store.set((s) => {
      s.setup = step;
      if (isLive()) return;  // live: competitors and prompts come from the read and the user, never the demo
      if ((step === "competitors" || step === "found" || step === "review") && s.competitors.length === 0 && s.siteRead?.status !== "failed") s.competitors = demoCompetitors().map((c) => ({ ...c, on: false }));   // off until they pick
      if ((step === "prompts" || step === "agent") && s.prompts.length === 0) s.prompts = demoPrompts();
    });
  },
  connect(what: "searchConsole" | "claude", on: boolean) {
    // Live: connecting means signing in to the real thing on Connections (their AI on their own machine, or
    // Search Console through the connections service), never a tick here.
    if (isLive() && on) { if (typeof window !== "undefined") window.location.assign(`/connections#${what === "claude" ? "claude" : "search-console"}`); return; }
    store.set((s) => { s.connections[what] = on; });
  },
  /** Live screens' "connected" flag, kept in step with the server's real connection (no redirect). */
  syncConnected(what: "searchConsole" | "claude", on: boolean) { store.set((s) => { s.connections[what] = on; }); },
  setPublish(p: State["connections"]["publish"]) { store.set((s) => { s.connections.publish = p; }); },
  /** Live: the blog we found after GitHub or Webflow connected. Keeps who merges. */
  setPublishTarget(t: PublishTarget) {
    store.set((s) => {
      const cur = s.connections.publish;
      s.connections.publish = {
        ...(cur?.kind === t.kind ? cur : {}), kind: t.kind, detected: t,
        ...(t.found ? (t.kind === "github" ? { repo: t.repo, folder: t.folder, branch: t.branch } : { site: t.siteName, collection: t.collectionName })
          // A repository picked without a posts folder yet still counts as the repository (never a stale one).
          : t.kind === "github" && t.repo ? { repo: t.repo, branch: t.branch, folder: undefined } : {}),
      };
    });
  },
  setTool(key: string, v: { as: string; at: string; expired?: boolean } | null, seed: Record<string, { as: string; at: string; expired?: boolean } | null>) { store.set((s) => { s.connections.tools = { ...seed, ...s.connections.tools, [key]: v }; }); },
  /** Disconnect later, once the running work is done; undefined cancels. */
  setPendingDisconnect(key: string, when?: string) { store.set((s) => { const p = { ...(s.connections.pending ?? {}) }; if (when) p[key] = when; else delete p[key]; s.connections.pending = p; }); },
  removeCompetitor(domain: string) { store.set((s) => { const i = s.competitors.findIndex((c) => c.domain === domain); if (i >= 0) { s.removedCompetitor = { c: s.competitors[i]!, i, at: now() }; s.competitors.splice(i, 1); } }); },
  undoRemoveCompetitor() { store.set((s) => { const r = s.removedCompetitor; if (r) { s.competitors.splice(r.i, 0, r.c); s.removedCompetitor = undefined; } }); },
  /** The competitors read just now (the line under each says when). */
  markCompetitorsRead(domains: string[]) { store.set((s) => { const at = new Date().toISOString(); for (const c of s.competitors) if (domains.includes(c.domain)) c.readAt = at; }); },
  toggleCompetitor(domain: string) { store.set((s) => { const c = s.competitors.find((x) => x.domain === domain); if (c) { c.on = !c.on; if (c.on) c.mine = true; } }); },
  /** Adds a competitor and starts reading it. Returns why it couldn't, or "" when it's added. `agreed`: the monthly
   *  cost of the checks with it, as shown before the click (needed past COMPETITOR_ASK; the server checks it). */
  addCompetitor(domain: string, agreed?: number): string {
    const d = domain.trim().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "").toLowerCase();
    const s0 = store.get();
    if (!/^([a-z0-9-]+\.)+[a-z]{2,}$/.test(d)) return "That doesn't look like a website";
    if (d === (s0.context?.site ?? "").replace(/^www\./, "")) return "That's you";
    const have = s0.competitors.find((c) => c.domain === d);
    if (have?.on) return "Already on your list";
    const watched = s0.competitors.filter((c) => c.on).length;
    if (watched >= COMPETITOR_LIMIT) return `${COMPETITOR_LIMIT} of ${COMPETITOR_LIMIT} tracked · remove one to add another`;
    if (watched >= COMPETITOR_ASK && typeof agreed !== "number") return COMPETITOR_ASK_LINE;
    // Demo-only: the "reading" steps belong to the demo watch; live has no fake first check.
    const reading = isLive() ? undefined : { at: now() };
    // Found earlier but not picked (e.g. at setup): switch it on instead of saying it's already there.
    if (have) { store.set((s) => { const c = s.competitors.find((x) => x.domain === d); if (c) { c.on = true; c.mine = true; if (reading) c.reading = reading; } }); return ""; }
    // `mine`: added by them, so a market change keeps it.
    store.set((s) => { s.competitors.push({ domain: d, why: "You added this", on: true, mine: true, ...(reading ? { reading } : {}) }); });
    return "";
  },
  retryCompetitor(domain: string) { store.set((s) => { const c = s.competitors.find((x) => x.domain === domain); if (c) c.reading = { at: now() }; }); },
  setPrompt(id: string, text: string) { store.set((s) => { const p = s.prompts.find((x) => x.id === id); if (p) p.text = text; }); },
  /** `source`: where a suggested prompt came from; typed ones show "Added by you". Skips duplicates. */
  addPrompt(text: string, source?: string) { store.set((s) => { const t = text.trim(); const later = s.prompts.length > 0; if (t && !s.prompts.some((p) => p.text.trim().toLowerCase() === t.toLowerCase())) s.prompts.push({ id: uid(), text: t, ...(source ? { source } : {}), ...(later ? { waiting: true } : {}) }); }); },
  /** Change a question's words (its answers come from the next check). */
  editPrompt(id: string, text: string) { store.set((s) => { const p = s.prompts.find((x) => x.id === id); const t = text.trim(); if (p && t && t !== p.text) { p.text = t; p.waiting = true; } }); },
  /** Performance › Keywords "Track" adds a keyword to the weekly rank checks. */
  trackKeyword(keyword: string, volume?: number) { store.set((s) => { const k = keyword.trim(); if (!k) return; s.trackedKeywords ??= []; if (s.trackedKeywords.some((t) => t.keyword.toLowerCase() === k.toLowerCase())) return; s.trackedKeywords.push({ keyword: k, ...(volume ? { volume } : {}), at: new Date().toISOString() }); s.toast = { at: now(), href: "/tools/rank-tracker", text: `Tracking “${k}” · checked every Monday` }; }); },
  setAiEngines(list: string[]) { store.set((s) => { const ok = ["ChatGPT", "Gemini", "AI Overview", "Claude", "Perplexity"]; const v = ok.filter((e) => list.includes(e)); s.aiEngines = v.length ? v : undefined; }); },
  untrackKeyword(keyword: string) { store.set((s) => { s.trackedKeywords = (s.trackedKeywords ?? []).filter((t) => t.keyword.toLowerCase() !== keyword.toLowerCase()); }); },
  removePrompt(id: string) { store.set((s) => { s.prompts = s.prompts.filter((p) => p.id !== id); }); },
  setCadence(n: number) { store.set((s) => { s.cadence = n; redate(s); }); },
  finishSetup() {
    store.set((s) => { s.setup = "done"; if (isLive()) return; s.discovery = "running"; s.discoveryStep = 0; s.discoveryAt = now(); s.audit = { state: "running", pages: [] }; s.pending.push({ kind: "audit", due: now() + 6000, data: {} }); });
  },
};
