// Live Search: each automatic step is a job on the server; this asks for them and applies the results.
// `starting` is the one in-flight set for the tab.
import { jobKey, pollJobs, startJob, type JobKind, type JobView } from "../search-live";
import { pageKind } from "../search-kit";
import { spent } from "../search-costs";
import { uid } from "../uid";
import type { Block, Candidate, Page, State } from "../types";
import { now, stamp, store } from "./state";
import { current, notify, openAmber, openRed, pageLog } from "./page-kit";
import { publishNow } from "./publish";
import { NOT_RELEVANT } from "./actions-plan";
import { needsMeaning, outlineCheckOn, writerNotes } from "../page-review";
import { placeLinksTo } from "./articles";
import { addStop, clearStops } from "./stops";
import { pollCompetitorRead } from "./competitor-read";
import { aboutText } from "../../pipeline/search/meaning";

// ---- Search live: each automatic step is a job on the server --------------------------------------------------------
// ensureJob asks for a job once per (kind, page); the poller in StoreProvider applies results with applyJob.
// Credits are held on the server when the job is asked for; a failed job gives them back and the page says what
// happened.
const starting = new Set<string>();
const marketOf = (s: State, p?: Page) => p?.market ?? { country: s.context?.country ?? "", language: s.context?.language ?? "" };
const planInput = (s: State) => ({
  site: s.context?.site ?? "", company: s.context?.company ?? "", offerings: s.context?.offerings ?? [], buyers: s.context?.buyers ?? "",
  competitors: s.competitors.filter((c) => c.on).map((c) => c.domain), market: marketOf(s), rules: s.rules,
  // the pitch tells a services firm from a software seller; extra markets from Settings are searched too.
  pitch: s.context?.pitch ?? "", markets: (s.context?.markets ?? []).map((country) => ({ country, language: s.context?.language ?? "English" })),
});
/** Proof that fits a page: items whose topics or text share a word with the keyword, else the newest few. */
const proofFor = (s: State, keyword: string) => {
  const words = keyword.toLowerCase().split(/\W+/).filter((w) => w.length > 3).map((w) => w.replace(/s$/, ""));
  const fits = s.proof.filter((x) => [...x.topics, x.fact].some((t) => words.some((w) => t.toLowerCase().includes(w))));
  return (fits.length ? fits : s.proof).slice(0, 3);
};
const existingPages = (s: State) => [
  ...(s.audit?.pages ?? []).map((x) => ({ url: x.url, keyword: x.keyword })),
  ...s.pages.filter((x) => x.publish?.liveUrl).map((x) => ({ url: x.publish!.liveUrl!, keyword: x.keyword })),
];

/**: a new article on a topic the site already has a page for links to that page (and never rewrites it). */
const withLinksTo = (pages: { url: string; keyword: string }[], p: Page) => (p.linksTo && !pages.some((x) => x.url.replace(/^https?:\/\/[^/]+/i, "") === p.linksTo) ? [{ url: p.linksTo, keyword: p.keyword }, ...pages] : pages);
const linkNote = (p: Page, notes: string | undefined) => (p.linksTo ? [notes, `This is a new article. The company's own page ${p.linksTo} sells this service: link to it once where a reader would want the service (in linksOut). Don't rewrite or copy that page.`].filter(Boolean).join("\n\n") : notes);

/** Jobs the engine asked for while it runs on the server (pipeline/b/search-engine.ts starts them before it saves:
 *  there's no web address or sign-in to call there, and an answer arriving after the save would be lost). */
export type ServerStart = { k: string; kind: JobKind; ref: string; input: unknown };
let serverStarts: ServerStart[] = [];
export const takeServerStarts = () => { const x = serverStarts; serverStarts = []; return x; };

function ensureJob(s: State, kind: JobKind, ref: string, input: () => unknown): boolean {
  s.jobs ??= {};
  const k = jobKey(kind, ref);
  if (s.jobs[k] || starting.has(k)) return false;
  s.jobs[k] = { id: "", kind, ref, at: now() };
  // Asked again: its last stop leaves Work.
  clearStops(s, kind === "outline" || kind === "draft" ? (x) => x === kind || x === "research" : kind, ref);
  const body = input();
  if (typeof window === "undefined") { serverStarts.push({ k, kind, ref, input: body }); return true; }
  starting.add(k);
  void startJob(kind, ref, body).then((r) => {
    starting.delete(k);
    store.set((x) => {
      x.jobs ??= {};
      if ("id" in r) x.jobs[k] = { id: r.id, kind, ref, at: now() };
      else { delete x.jobs[k]; jobFailed(x, kind, ref, r.error); }
    });
  });
  return true;
}

/** Live: "Audit my pages" anywhere (Recommendations, onboarding) starts the same server job as Content audit. */
export const AUDIT_LIMIT = 50;
function startLiveAudit(s: State) {
  const site = s.context?.site ?? "";
  if (!site) return;
  s.audit = { state: "running", pages: s.audit?.pages ?? [], ...(s.audit?.ranAt ? { ranAt: s.audit.ranAt } : {}) };
  // the plan's keywords go with it, so each page is scored against the search it should win (not a person's
  // name from Search Console, not its own title).
  const targets = s.candidates.filter((c) => c.section !== "notfor").slice(0, 150).map((c) => ({ keyword: c.keyword, url: c.url ?? c.linksTo ?? null, stage: c.stage ?? null, volume: c.volume, position: c.ranks?.you ?? null }));
  ensureJob(s, "audit", "audit", () => ({ site, market: marketOf(s), limit: AUDIT_LIMIT, company: s.context?.company ?? "", offerings: s.context?.offerings ?? [], targets }));
}

function jobFailed(s: State, kind: JobKind, ref: string, error: string) {
  // every stop is said in the chat and kept in Work with its next step (the old shell's toast stays too).
  addStop(s, kind, ref, error);
  if (kind === "outreach") { const o = s.outreach?.find((x) => x.domain === ref); if (o) { o.state = "draft"; o.error = error; } s.toast = { at: now(), text: `Outreach email: ${error}` }; return; }
  if (kind === "audit") {
    s.audit = s.audit?.pages.length ? { state: "done", pages: s.audit.pages, ...(s.audit.ranAt ? { ranAt: s.audit.ranAt } : {}) } : undefined;
    s.toast = { at: now(), href: /search console/i.test(error) && /connect/i.test(error) ? "/connections#search-console" : "/audit", text: `Content audit: ${error}` };
    return;
  }
  if (kind === "plan") { s.discovery = "idle"; s.planError = error; s.toast = { at: now(), href: /wallet|credit|not enough/i.test(error) ? "/settings/plan?add=1" : "/search", text: `Keyword plan: ${error}` }; return; }
  if (kind === "check_live") { const p = s.pages.find((x) => x.id === ref); if (p?.publish) p.publish = { ...p.publish, checking: undefined, checkError: error }; return; }
  if (kind === "page_check") { s.pageChecks = (s.pageChecks ?? []).filter((c) => c.id !== ref); s.toast = { at: now(), text: `Page check: ${error}` }; return; }
  const p = s.pages.find((x) => x.id === ref); if (!p) return;
  pageLog(p, error);
  // An imported article's check against the top 10 failed: it stays In review, the button comes back.
  if (kind === "research" && p.imported) { p.checkingTop = undefined; s.toast = { at: now(), href: `/content/${p.id}`, text: `Check against the top 10: ${error}` }; return; }
  if (kind === "revise") { p.state = "review"; p.notes.filter((n) => n.status === "sent").forEach((n) => { n.status = "draft"; }); }
  else { p.state = "queued"; p.go = false; p.startError = error; }
  s.toast = { at: now(), href: `/content/${p.id}`, text: `“${p.keyword}”: ${error}` };
}

/** One live step for a page that's researching, writing or working through notes. Returns true when it changed state. */
function liveStep(s: State, p: Page): boolean {
  const claude = s.connections.claude;
  if (p.state === "researching") {
    if (!p.research) return ensureJob(s, "research", p.id, () => ({ keyword: p.searchAs ?? p.keyword, market: marketOf(s, p), site: s.context?.site ?? "", basisTop: p.basisTop ?? 10, company: s.context?.company ?? "", offerings: s.context?.offerings ?? [],
      // The company's own words, so a keyword that means something else in the results is asked about.
      about: aboutText(s.context), meaningPicked: !!p.meaning }));
    // A keyword that can mean two things: nothing is written until they say which.
    if (needsMeaning(p)) return false;
    if (!p.outline) {
      if (!claude) { p.state = "waiting_claude"; pageLog(p, "Brief ready · waiting for your Claude"); return true; }
      return ensureJob(s, "outline", p.id, () => ({
        keyword: p.keyword, research: p.research, context: s.context, proof: s.proof.filter((x) => p.proofIds.includes(x.id)), rules: s.rules,
        existingPages: withLinksTo(existingPages(s), p), kind: p.kind ?? pageKind(p.keyword, p.action, p.url), instructions: linkNote(p, writerNotes(p)),
      }));
    }
    if (outlineCheckOn(s) && !p.briefOk) return false;
    p.state = claude ? "writing" : "waiting_claude"; p.t = now(); return true;
  }
  if (p.state === "writing") {
    if (!p.outline) { p.state = "researching"; return true; }
    return ensureJob(s, "draft", p.id, () => ({
      keyword: p.keyword, outline: p.outline, research: p.research, context: s.context, proof: s.proof.filter((x) => p.proofIds.includes(x.id)),
      rules: s.rules, voice: s.context?.voice, instructions: linkNote(p, writerNotes(p)), namesOk: p.competitorsOk, competitors: s.competitors.filter((c) => c.on).map((c) => c.domain),
    }));
  }
  if (p.state === "changes") {
    const notes = p.notes.filter((n) => n.status === "sent");
    if (!notes.length) { p.state = "review"; return true; }
    return ensureJob(s, "revise", p.id, () => ({ keyword: p.keyword, instructions: writerNotes(p), namesOk: p.competitorsOk, blocks: current(p).blocks, notes, proof: s.proof, rules: s.rules, context: s.context, research: p.research, competitors: s.competitors.filter((c) => c.on).map((c) => c.domain) }));
  }
  return false;
}

/** An outline straight from the research, for "write it yourself" pages: the headings the top pages share, no AI. */
const outlineFromResearch = (p: Page): NonNullable<Page["outline"]> => {
  const r = p.research!; const title = p.keyword.replace(/^./, (c) => c.toUpperCase());
  const sections = r.headings.slice(0, 8).map((h) => ({ h: h.h, tag: "everyone" as const, question: h.h, terms: [], block: "paragraph" as const }));
  return { angle: "", angles: [], titles: [title], title, meta: "", sections, linksOut: [], linksIn: [], schema: "Article", target: Math.round((r.wordRange[0] + r.wordRange[1]) / 2) };
};

/** Put a finished job's result into the workspace, in the shapes the screens already use. */
function applyJob(s: State, j: JobView) {
  const r = j.result;
  if (j.kind === "outreach") {   // the email the customer's AI wrote
    const o = s.outreach?.find((x) => x.domain === j.ref); if (!o) return;
    Object.assign(o, { state: "draft", subject: String(r?.subject ?? ""), body: String(r?.body ?? ""), facts: r?.facts ?? [], error: undefined });
    notify(s, `Outreach email to ${j.ref} is ready`, "/recommendations?tab=mentions");
    return;
  }
  if (j.kind === "plan") {
    const ruleWords = s.rules.map((x) => x.toLowerCase().split(":").pop()!.trim()).filter(Boolean);
    // Ideas you hid stay hidden in the new plan (by any of their keywords).
    const hid = new Set(s.candidates.filter((c) => c.notForReason === NOT_RELEVANT).flatMap((c) => [c.keyword, ...c.related]));
    s.candidates = (r?.candidates ?? []).map((c: Candidate) => ([c.keyword, ...(c.related ?? [])].some((k) => hid.has(k)) ? { ...c, section: "notfor", was: c.section, ticked: false, notForReason: NOT_RELEVANT }
      : ruleWords.some((w) => c.keyword.includes(w)) ? { ...c, section: "notfor", ticked: false, notForReason: "Matches one of your rules" } : c));
    s.topics = r?.topics ?? []; s.kwStep = "map"; s.discovery = "done"; s.planError = undefined; s.planSources = r?.sources ?? null;
    notify(s, `Your keyword plan is ready · ${s.candidates.filter((c) => c.section !== "notfor").length} pages to pick from`, "/keywords");
    return;
  }
  if (j.kind === "check_live") {
    const p = s.pages.find((x) => x.id === j.ref); if (!p) return;
    p.checkAttempts = (p.checkAttempts ?? 0) + 1;
    if (r?.ok) { const k = p.publish?.kind ?? "export"; publishNow(s, p, "export"); p.publish!.kind = k; p.publish!.liveUrl = r.url; p.publish!.checking = undefined; }
    else p.publish = { ...p.publish!, checking: undefined, checkError: r?.reason ?? "We couldn't find the new page there yet. Check the link, then try again." };
    return;
  }
  // The chain the job recorded sits beside the check's result, not inside it (pipeline/search/jobs.ts folds it on):
  // keep it, so Refresh a page names the tools it ran on and what each cost (SPEC decision 1).
  if (j.kind === "page_check") { const c = s.pageChecks?.find((x) => x.id === j.ref); if (c) { Object.assign(c, r?.check ?? r, { state: "done", ranAt: stamp() }); if (r?.sources?.steps?.length) c.sources = r.sources; } return; }
  if (j.kind === "audit") { s.audit = { state: "done", ranAt: r?.ranAt ?? stamp(), pages: r?.pages ?? [] }; return; }
  const p = s.pages.find((x) => x.id === j.ref); if (!p) return;
  if (j.kind === "research") {
    p.research = r?.research ?? r;
    // Which data tools answered and what each cost: named on screen, never the gateway.
    if (r?.sources?.steps?.length) p.sources = r.sources;
    // An imported article: only the score's targets and terms; the text and the stage stay as they are.
    if (p.imported) { p.checkingTop = undefined; pageLog(p, `Checked against the top ${p.research!.serp.length} for “${p.keyword}”${spent(j.costUsd)}`); return; }
    p.proofIds = proofFor(s, p.keyword).map((x) => x.id);
    pageLog(p, `Researched ${p.research!.serp.length} ranking pages${spent(j.costUsd)}`);
    if (needsMeaning(p) && !p.selfWrite) { const m = p.research!.meaning!; pageLog(p, `Brief paused · “${m.term}” can mean ${m.options.map((o) => o.label).join(" or ")}`); notify(s, `Which ${m.term} do you mean in “${p.keyword}”?`, `/content/${p.id}`); }
    if (p.selfWrite) {
      p.outline = outlineFromResearch(p);
      const bl: Block[] = [{ id: uid(), kind: "h1", text: p.outline.title }, ...p.outline.sections.flatMap((x) => [{ id: uid(), kind: "h2" as const, text: x.h }, { id: uid(), kind: "p" as const, text: "" }])];
      p.versions = [{ v: 1, at: stamp(), blocks: bl, by: "you" }]; p.flags = []; p.state = "review"; p.round = 1; pageLog(p, "Brief ready · an empty draft from the outline, for you to write");
    }
    return;
  }
  if (j.kind === "outline") {
    p.outline = r;
    p.outline!.linksOut = (p.outline!.linksOut ?? []).filter((l) => l.url !== p.url);
    p.outline!.linksIn = (p.outline!.linksIn ?? []).filter((l) => l.url !== p.url);
    if (outlineCheckOn(s) && !p.briefOk) { pageLog(p, "Outline ready · waiting for your OK"); notify(s, `The outline for “${p.keyword}” is ready to approve`, `/content/${p.id}`); return; }
    p.state = s.connections.claude ? "writing" : "waiting_claude"; p.t = now();
    pageLog(p, p.state === "writing" ? "Outline ready · writing" : "Brief ready · waiting for your Claude");
    return;
  }
  if (j.kind === "draft") {
    const blocks: Block[] = r?.blocks ?? []; const flags = (r?.flags ?? []).filter((f: { blockId: string }) => blocks.some((b) => b.id === f.blockId));
    if (p.versions.length) p.versions.push({ v: p.versions.length + 1, at: stamp(), blocks: blocks.map((b) => ({ ...b, changed: true })), by: "claude", facts: r?.facts });
    else p.versions = [{ v: 1, at: stamp(), blocks, by: "claude", facts: r?.facts }];
    p.flags = flags;
    // Same as the demo: mechanical must-fixes are applied for you (and can be undone); customer results always wait for you.
    for (const f of p.flags.filter((x) => x.level === "red" && x.state === "open" && x.fix && x.kind !== "Customer result needed")) {
      const b = current(p).blocks.find((x) => x.id === f.blockId); if (!b) continue;
      f.was = b.text; b.text = f.fix; b.changed = true; f.state = "fixed"; f.auto = true;
    }
    placeLinksTo(p);
    p.round += 1; p.state = "review"; pageLog(p, `Draft ${p.versions.length} ready · ${openRed(p)} must-fix, ${openAmber(p)} to consider`);
    notify(s, `Draft ready: “${p.keyword}” · about 10 min to review`, `/content/${p.id}`);
    return;
  }
  if (j.kind === "revise") {
    const sent = p.notes.filter((n) => n.status === "sent");
    if (r?.blocks?.length) p.versions.push({ v: p.versions.length + 1, at: stamp(), blocks: r.blocks, by: "claude", facts: r?.facts });
    // A competitor this round named without being asked waits for a yes, once per block.
    for (const f of (r?.flags ?? []) as Page["flags"]) if (!p.flags.some((x) => x.kind === f.kind && x.blockId === f.blockId)) p.flags.push(f);
    for (const x of r?.replies ?? []) { const n = p.notes.find((y) => y.id === x.id); if (n) { n.status = x.status; n.reply = x.reply; n.ruleOffered = !!x.rule; } }
    p.notes.filter((n) => n.status === "sent").forEach((n) => { n.status = "nochange"; n.reply ??= "No change needed."; });
    p.round += 1; p.state = "review";
    pageLog(p, `Worked through ${sent.length} note${sent.length === 1 ? "" : "s"} · version ${p.versions.length}`);
    notify(s, `Your notes on “${p.keyword}” are done · version ${p.versions.length}`, `/content/${p.id}`);
  }
}

/** Steps their own AI does, and how long one may take before we say it didn't answer. */
const AI_KINDS = new Set<string>(["outline", "draft", "revise"]);
export const AI_LIMIT_MS = 10 * 60_000;

/** The poller (live only): every few seconds, check the jobs in flight and apply the finished ones. */
async function pollLive() {
  await pollCompetitorRead();
  const s0 = store.get();
  const all = Object.entries(s0.jobs ?? {});
  // A job that never got an id (the tab closed while it was being asked for) is dropped after a minute, so it's asked again.
  const stale = all.filter(([k, j]) => !j.id && !starting.has(k) && now() - j.at > 60_000).map(([k]) => k);
  const ids = all.filter(([, j]) => j.id).map(([, j]) => j.id);
  const res = ids.length ? await pollJobs(ids) : [];
  if (res === null && !stale.length) return;
  const finished = (res ?? []).filter((j) => j.status === "done" || j.status === "failed" || j.status === "waiting_ai");
  // their AI writing an outline, a draft or changes that hasn't answered in 10 minutes is stopped and said so,
  // never left spinning ("Waiting for your AI" sat for a day on 1 Dec).
  const slow = (res ?? []).filter((j) => AI_KINDS.has(j.kind) && (j.status === "queued" || j.status === "running") && now() - (s0.jobs?.[jobKey(j.kind, j.ref)]?.at ?? now()) > AI_LIMIT_MS);
  if (!finished.length && !stale.length && !slow.length) return;
  store.set((s) => settleJobs(s, finished, stale, slow));
}

/** Apply what the job poll found: finished jobs land, stale asks are dropped, AI that's gone quiet is stopped. */
export function settleJobs(s: State, finished: JobView[], stale: string[], slow: JobView[]) {
    s.jobs ??= {};
    for (const k of stale) delete s.jobs[k];
    for (const j of finished) {
      const k = jobKey(j.kind, j.ref);
      if (s.jobs[k]?.id !== j.id) continue;
      delete s.jobs[k];
      if (j.status === "done") applyJob(s, j);
      else if (j.status === "waiting_ai" && j.kind === "outreach") jobFailed(s, j.kind, j.ref, j.error ?? "Waiting for your Claude or ChatGPT · reconnect it, then try again");
      else if (j.status === "waiting_ai") { const p = s.pages.find((x) => x.id === j.ref); if (p) { p.state = "waiting_claude"; pageLog(p, j.error ?? "Waiting for your Claude"); } }
      else jobFailed(s, j.kind, j.ref, j.error ?? "That didn't work this time. Try again in a few minutes.");
    }
    for (const j of slow) {
      const k = jobKey(j.kind, j.ref);
      if (s.jobs[k]?.id !== j.id) continue;
      delete s.jobs[k];
      jobFailed(s, j.kind, j.ref, "Your AI hasn't answered for 10 minutes. Nothing was lost");
    }
}
/** The same poll, on the server: which of these jobs finished, and which AI jobs have gone quiet. */
export function serverSettle(s: State, res: JobView[]) {
  const finished = res.filter((j) => j.status === "done" || j.status === "failed" || j.status === "waiting_ai");
  const slow = res.filter((j) => AI_KINDS.has(j.kind) && (j.status === "queued" || j.status === "running") && now() - (s.jobs?.[jobKey(j.kind, j.ref)]?.at ?? now()) > AI_LIMIT_MS);
  // An ask from before this fix (no id, nothing queued to start it) is dropped after a minute, so it's asked again.
  const stale = Object.entries(s.jobs ?? {}).filter(([, j]) => !j.id && now() - j.at > 60_000).map(([k]) => k);
  if (finished.length || slow.length || stale.length) settleJobs(s, finished, stale, slow);
}
export { marketOf, planInput, ensureJob, startLiveAudit, liveStep, pollLive, jobFailed };
