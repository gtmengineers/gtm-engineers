// The background engine: pending demo jobs resumed after a reload, and the automatic steps on a timer.
import { aiWriter } from "../ai-connections";
import { demoCandidates, demoCompetitors, demoContext, demoDraft, demoFacts, demoOutline, demoPageCheck, demoProofItems, demoResearch, demoSitePages, demoTopics, replyToNote } from "../demo-lazy";
import { isLive } from "../mode";
import { pageKind } from "../search-kit";
import { uid } from "../uid";
import type { Block, ProofKind, State } from "../types";
import { MAX_IN_FLIGHT, addDays, now, stamp, store, today } from "./state";
import { current, newVersion, notify, openAmber, openRed, pageLog, repurposeOne, usedIn } from "./page-kit";
import { borrowedDrafts } from "../demo-clean";
import { outlineCheckOn } from "../page-review";
import { READ_STEPS, readingStep } from "./competitors";
import { publishNow } from "./publish";
import { addExample, followOutline, rewriteFor } from "./drafts";
import { ensureJob, liveStep, planInput } from "./live-jobs";
import { needsUpgrade, placeLinksTo, upgradeArticles } from "./articles";
import { demoPageCheckSources, demoPlanSources, demoSources } from "../search-sources";

/** Background jobs, resumed on any page and after a reload. Returns true if anything changed. */
function runPending(s: State): boolean {
  let changed = false;
  // Live: "your AI is connected" is the real state of their Claude/ChatGPT on their own machine.
  if (isLive()) { const on = aiWriter() !== null; if (s.connections.claude !== on) { s.connections.claude = on; changed = true; } }
  if (!s.pending) s.pending = [];
  const due = s.pending.filter((j) => j.due <= now());
  for (const j of due) {
    changed = true;
    if (j.kind === "readSite" && (isLive() || /fail|unreachable|broken|offline|doesnotexist|does-not-exist|invalid/i.test(String(j.data.url)))) {
      // The in-browser fallback can't reach it either: the honest failure state with empty fields, never Fernway's data.
      const domain = String(j.data.url).replace(/^https?:\/\//, "").replace(/\/.*$/, "");
      s.readingSite = false; s.siteRead = { domain, status: "failed", steps: [], error: `We couldn't read ${domain}.` };
      s.context = { site: domain, company: domain.split(".")[0]!.replace(/^./, (c) => c.toUpperCase()), offerings: [], buyers: "", country: "United States", countryGuessed: true, language: "English", sellerType: "product", voice: "", productFacts: [] };
      if (s.setup === "website") s.setup = "found"; s.members ??= [{ email: "you", role: "Owner", state: "active" }];
    } else if (j.kind === "readSite") { s.readingSite = false; s.context = demoContext(String(j.data.url)); if (s.setup === "website") s.setup = "found"; if (s.competitors.length === 0) s.competitors = demoCompetitors(); s.members ??= [{ email: "you", role: "Owner", state: "active" }]; }
    if (j.kind === "proofSource") {
      const { id, kind, label } = j.data as { id: string; kind: ProofKind; label: string };
      const src = s.proofSources.find((x) => x.id === id);
      if (src && isLive()) { src.status = "error"; src.error = "Reading files and links isn't connected yet."; }
      else if (src) {
        if (/private|locked/i.test(label)) { src.status = "error"; src.error = "This link is private. Give view access, or upload the file."; }
        else { src.status = "read"; s.proof.push({ id: uid(), sourceId: id, fact: kind === "text" ? label : `From “${label}”: a customer result we can quote (read from the source).`, type: kind === "text" && /\d/.test(label) ? "number" : "case study", date: today().slice(0, 7), topics: ["contract management"] }); }
      }
    }
    if (j.kind === "pageCheck") { const c = s.pageChecks?.find((x) => x.id === j.data.id); if (c) Object.assign(c, demoPageCheck(c.url, c.keyword, s.audit?.pages.find((x) => x.url === c.url) ?? demoSitePages().find((x) => x.url === c.url)), { state: "done", ranAt: stamp(), sources: demoPageCheckSources(c.url, c.keyword) }); }
    if (j.kind === "audit") { s.audit = { state: "done", ranAt: stamp(), pages: isLive() ? [] : demoSitePages() }; }
    // Demo: an imported article checked against the top 10: the score gets its targets; the text stays.
    if (j.kind === "checkTop") { const p = s.pages.find((x) => x.id === j.data.pageId); if (p) { const kind = pageKind(p.keyword, p.action, p.url); p.research = demoResearch(p.keyword, p.ranks, s.context?.site, kind === "feature" ? "renewal" : kind); p.sources = demoSources(p.keyword, p.research.serp.length); p.checkingTop = undefined; pageLog(p, `Checked against the top ${p.research.serp.length} for “${p.keyword}”`); } }
    if (j.kind === "toolRun") { const r = s.toolRuns?.find((x) => x.id === j.data.id); if (r) { r.state = "done"; r.doneAt = new Date().toISOString(); } }
    if (j.kind === "checkLive") {
      const p = s.pages.find((x) => x.id === j.data.pageId); const url = String(j.data.url);
      if (p) {
        const host = url.replace(/^https?:\/\//, "").split("/")[0]; p.checkAttempts = (p.checkAttempts ?? 0) + 1;
        if (host.replace(/^www\./, "") !== s.context?.site) p.publish = { ...p.publish!, checking: undefined, checkError: `That link isn't on ${s.context?.site}. Paste the address of the page on your site.` };
        else if (p.action === "improve" && p.checkAttempts < 2) p.publish = { ...p.publish!, checking: undefined, checkError: `That page is still showing the old version (we didn't find the new title “${p.outline?.title.slice(0, 40)}…”). Update it on your site, then check again.` };
        else { publishNow(s, p, p.publish?.kind ?? "export"); p.publish!.liveUrl = url; p.publish!.checking = undefined; const li = p.outline?.linksIn.filter((l) => l.accepted !== false) ?? []; if (li.length) pageLog(p, `Found the links to it on ${li.map((l) => l.url).join(", ")}`); }
      }
    }
    if (j.kind === "demoProof" && !isLive()) { const ids = j.data.ids as string[]; s.proofSources.forEach((x) => { if (ids.includes(x.id)) x.status = "read"; }); s.proof.push(...demoProofItems(ids)); }
    if (j.kind === "keywordNotes") {
      s.keywordNotes.filter((n) => n.status === "sent").forEach((n) => {
        const t = n.text.toLowerCase(); const c = n.blockId ? s.candidates.find((x) => x.id === n.blockId) : undefined;
        if (c && /(not us|don'?t|isn'?t|never|not for)/.test(t)) { c.section = "notfor"; c.ticked = false; c.notForReason = n.text; n.status = "changed"; n.reply = `Moved “${c.keyword}” to Not a fit.`; n.ruleOffered = true; }
        else if (/\?/.test(t)) { n.status = "needs"; n.reply = "Do you want me to add more comparison pages (“X vs Y”), or keep to guides?"; }
        else if (/redlin|we don'?t do|not us|no /.test(t)) { const hit = s.candidates.filter((x) => x.section !== "notfor" && t.split(/\W+/).some((w) => w.length > 4 && x.keyword.includes(w))); hit.forEach((x) => { x.section = "notfor"; x.ticked = false; x.notForReason = n.text; }); n.status = "changed"; n.reply = hit.length ? `Moved ${hit.map((x) => `“${x.keyword}”`).join(", ")} to Not a fit.` : "Noted. Nothing in the current list matched; future suggestions will leave it out."; n.ruleOffered = true; }
        else { n.status = "changed"; n.reply = "Updated the list as you asked."; }
      });
      s.keywordRound += 1;
    }
  }
  if (due.length) s.pending = s.pending.filter((j) => !due.includes(j));
  if (s.discovery === "running" && s.discoveryAt) {
    const step = Math.min(6, Math.floor((now() - s.discoveryAt) / 900));
    if (step !== s.discoveryStep) { s.discoveryStep = step; changed = true; }
    if (isLive()) { if (ensureJob(s, "plan", "plan", () => planInput(s))) changed = true; }
    else if (now() - s.discoveryAt > 6 * 900 + 600) {
      const ruleWords = s.rules.map((r) => r.toLowerCase());
      s.candidates = demoCandidates().map((c) => (ruleWords.some((r) => c.keyword.includes(r.split(":").pop()!.trim())) ? { ...c, section: "notfor", ticked: false, notForReason: "Matches one of your rules" } : c));
      s.topics = demoTopics(); s.kwStep = "map";
      s.candidates.forEach((c) => { if (c.topic === "t-redline") c.ticked = false; });
      // The tools the plan took, with the one out of capacity and its backup (SPEC decision 1).
      s.planSources = demoPlanSources(s.context?.site ?? "", s.candidates.length);
      s.discovery = "done"; changed = true;
    }
  }
  return changed;
}
// ---- the automatic steps, run on a timer ----------------------------------------------------------------------------
/** A note asking for a customer result (needs your proof), not just "add an example" ("add a 30/60/90 day
 *  example" was answered as a missing customer case). */
const CUSTOMER_PROOF = /\b(customer|client|case stud|testimonial|real number|proof|logo)\w*/i;
/** Demo saves where a page carried another page's draft (and so repurposed pieces about that page): each gets its own
 *  draft from its keyword and title, and its pieces are made again from it. Once; a no-op after. */
function ownDrafts(s: State): boolean {
  const ids = borrowedDrafts(s.pages); if (!ids.size) return false;
  for (const p of s.pages.filter((x) => ids.has(x.id))) {
    const d = demoDraft(p.keyword, p.outline!.title, s.proof, pageKind(p.keyword, p.action, p.url));
    current(p).blocks = d.blocks;
    // Past review, its checks were settled: shown as fixed by your AI, not as new work on an approved page.
    p.flags = ["approved", "pr", "published"].includes(p.state) ? d.flags.map((f) => ({ ...f, state: "fixed" as const, auto: true })) : d.flags;
    if (p.repurpose?.length) p.repurpose = p.repurpose.map((r) => ({ ...repurposeOne(p, r.kind, s.context?.site, 0), state: r.state, postId: r.postId, href: r.href }));
  }
  return true;
}

function engineTick() {
  store.maybe(runPending);
  if (store.isLoaded() && !isLive()) store.maybe(ownDrafts);
  // once the company's copy is in, old "replace your service page" work becomes new articles.
  if (store.isLoaded() && needsUpgrade(store.get())) store.maybe(upgradeArticles);
  const s0 = store.get();
  if (s0.setup !== "done" || s0.paused) return;
  const T = s0.demoSpeed ? 1 : 30;
  store.maybe((s) => {
    let changed = false;
    // Competitors being read: fail the demo's "fail…" domains, finish the rest once every step is in.
    for (const c of s.competitors.filter((x) => x.reading && !x.reading.failed)) {
      if (/fail/.test(c.domain) && readingStep(c) >= 2) { c.reading = { ...c.reading!, failed: true }; changed = true; continue; }
      if (readingStep(c) >= READ_STEPS.length) { c.reading = undefined; s.toast = { at: now(), href: `/competitors/${c.domain}`, text: `${c.domain} added` }; changed = true; }
    }
    const inFlight = s.pages.filter((p) => ["researching", "writing", "changes"].includes(p.state) && !p.byJob).length;
    let slots = MAX_IN_FLIGHT - inFlight;
    const soon = addDays(today(), 10);
    // Pages start only when you start them, or when the start day you picked has come.
    const manual = true;
    for (const p of s.pages.filter((x) => x.state === "queued" && (manual ? x.go || (!!x.startOn && x.startOn <= today()) : x.due <= soon)).sort((a, b) => Number(!!b.go) - Number(!!a.go) || a.order - b.order)) {
      if (slots <= 0) break;
      p.state = "researching"; p.t = now(); p.startedOn = today(); if (p.due > today()) p.plannedFor = p.due; pageLog(p, p.due > today() ? `Started early (planned ${p.due}): a slot was free` : "Research started"); slots--; changed = true;
    }
    for (const p of s.pages) {
      if (p.byJob) continue; // a chat's job is writing it
      if (p.state === "writing" && !s.connections.claude) { p.state = "waiting_claude"; changed = true; continue; }
      // Live: research is a server job and their own AI writes the drafts there; nothing is made up here.
      if (isLive() && (p.state === "researching" || p.state === "writing" || p.state === "changes")) {
        if (liveStep(s, p)) changed = true;
        continue;
      }
      const age = (now() - (p.t ?? 0)) / 1000;
      if (p.state === "researching" && age > 3 * T && !p.research) {
        const kind = pageKind(p.keyword, p.action, p.url);
        p.research = demoResearch(p.keyword, p.ranks, s.context?.site, kind === "feature" ? "renewal" : kind);
        p.sources = demoSources(p.keyword, p.research.serp.length);
        const want = ({ "t-renewals": ["renewals"], "t-approvals": ["approval workflow"], "t-cm": ["contract management", "repository"], "t-templates": ["templates", "clauses"] } as Record<string, string[]>)[p.topic ?? ""] ?? [];
        const fits = s.proof.filter((x) => x.topics.some((t) => want.includes(t)) || x.topics.includes(p.keyword));
        p.proofIds = fits.slice(0, 3).map((x) => x.id);
        p.outline = demoOutline(p.keyword, fits, kind);
        // A rewrite keeps the page's own title (QA2: a refresh came back as "Contract checklist: what it is and how to use it").
        const own = p.action === "improve" && p.url ? s.audit?.pages.find((x) => x.url === p.url)?.title : undefined;
        if (own) { p.outline.title = own; p.outline.titles = [own, ...p.outline.titles.filter((t) => t !== own)]; }
        p.outline.linksOut = p.outline.linksOut.filter((l) => l.url !== p.url && !s.pages.some((x) => `/guides/${x.keyword.replace(/\s+/g, "-")}` === l.url && !["published", "approved", "pr"].includes(x.state)) && !/best-practices/.test(l.url));
        p.outline.linksIn = p.outline.linksIn.filter((l) => l.url !== p.url);
        pageLog(p, `Researched ${p.research.serp.length} ranking pages`);
        if (p.selfWrite) {
          // Write it yourself: an empty draft laid out from the outline, opened straight in the editor.
          const bl: Block[] = [{ id: uid(), kind: "h1", text: p.outline!.title }, ...p.outline!.sections.filter((x) => x.block !== ("skip" as string)).flatMap((x) => [{ id: uid(), kind: "h2" as const, text: x.h }, { id: uid(), kind: "p" as const, text: `Answer: ${x.question}` }])];
          p.versions = [{ v: 1, at: stamp(), blocks: bl, by: "you" }]; p.flags = []; p.state = "review"; p.round = 1; pageLog(p, "Brief ready · an empty draft from the outline, for you to write"); changed = true; continue;
        }
        if (outlineCheckOn(s) && !p.briefOk) { pageLog(p, "Outline ready · waiting for your OK"); changed = true; continue; }
        p.state = s.connections.claude ? "writing" : "waiting_claude"; p.t = now();
        if (p.state === "waiting_claude") pageLog(p, "Brief ready · waiting for your Claude");
        changed = true;
      } else if (p.state === "writing" && age > 4 * T) {
        const proof = s.proof.filter((x) => p.proofIds.includes(x.id));
        const raw = demoDraft(p.keyword, p.outline?.title ?? p.keyword, proof, pageKind(p.keyword, p.action, p.url));
        const blocks = p.outline ? followOutline(raw.blocks, p.outline) : raw.blocks; const flags = raw.flags.filter((f) => blocks.some((b) => b.id === f.blockId));
        const facts = usedIn(s, "search");
        if (p.versions.length) { p.versions.push({ v: p.versions.length + 1, at: stamp(), blocks: blocks.map((b) => ({ ...b, changed: true })), by: "claude", facts }); p.flags = flags; }
        else { p.versions = [{ v: 1, at: stamp(), blocks, by: "claude", facts }]; p.flags = flags; }
        for (const f of p.flags.filter((x) => x.level === "red" && x.state === "open" && x.fix && x.kind !== "Customer result needed")) {
          const b = current(p).blocks.find((x) => x.id === f.blockId); if (!b) continue;
          f.was = b.text; b.text = f.fix; b.changed = true; f.state = "fixed"; f.auto = true;
        }
        placeLinksTo(p);
        // internal links: only to pages that exist, never to itself
        if (p.outline) {
          p.outline.linksOut = p.outline.linksOut.filter((l) => l.url !== p.url && !s.pages.some((x) => `/guides/${x.keyword.replace(/\s+/g, "-")}` === l.url && !["published", "approved", "pr"].includes(x.state)) && !/best-practices/.test(l.url));
          p.outline.linksIn = p.outline.linksIn.filter((l) => l.url !== p.url);
          const bl = current(p).blocks; const faq = bl.findIndex((b) => b.kind === "h2" && b.text === "FAQ");
          if (p.outline.linksOut.length) bl.splice(faq >= 0 ? faq : bl.length, 0, { id: uid(), kind: "p", text: `Related: ${p.outline.linksOut.map((l) => l.anchor).join(" · ")}` });
        }
        p.round += 1; p.state = "review"; pageLog(p, `Draft ${p.versions.length} ready · ${openRed(p)} must-fix, ${openAmber(p)} to consider`);
        notify(s, `Draft ready: “${p.keyword}” · about 10 min to review`, `/content/${p.id}`); changed = true;
      } else if (p.state === "changes" && age > 3 * T) {
        const sent = p.notes.filter((n) => n.status === "sent");
        newVersion(p, "claude", (bl) => {
          for (const n of sent) {
            const qm = n.text.match(/^Answer this question in the FAQ: (.+)$/);
            if (qm) {
              const [q0, answer] = qm[1]!.split(" → "); const q = q0!.trim();
              const faq0 = bl.find((b) => b.kind === "faq");
              if (answer && faq0) { faq0.text = `${faq0.text}\n\nQ: ${q}\nA: ${answer.trim()}`; faq0.changed = true; n.status = "changed"; n.reply = "Added your answer to the FAQ, word for word."; continue; }
              const fact = demoFacts(p.keyword, pageKind(p.keyword, p.action, p.url)).find((f) => f.keys.some((k) => q.toLowerCase().includes(k.toLowerCase())));
              const faq = bl.find((b) => b.kind === "faq");
              if (fact && faq) { faq.text = `${faq.text}\n\nQ: ${q}\nA: ${fact.text}`; faq.changed = true; n.status = "changed"; n.reply = `Added it to the FAQ, answered from what the top pages and AI answers say (${fact.source}).`; }
              else { n.status = "needs"; n.reply = "I only add answers I can back up, and none of the top pages answer this one directly. Reply with your answer and I'll add it word for word."; }
              continue;
            }
            const r = replyToNote(n.text); n.status = r.status; n.reply = r.reply; n.ruleOffered = r.rule;
            if (CUSTOMER_PROOF.test(n.text) && s.proof.length === 0 && !/→/.test(n.text)) { n.status = "needs"; n.reply = "You haven't added any customer examples yet, and I never make one up. Reply with a real one ([customer] went from [before] to [after]) and I'll work it in."; continue; }
            if (/→/.test(n.text) && CUSTOMER_PROOF.test(n.text)) { const fact = n.text.split("→").pop()!.trim(); n.reply = addExample(s, p, bl, fact, n.blockId, true); n.status = n.reply.startsWith("That result is already") ? "nochange" : "changed"; continue; }
            const unused = s.proof.filter((x) => !bl.some((y) => y.text.includes(x.fact.replace(/\.$/, ""))) && x.topics.some((t) => p.keyword.includes(t.replace(/s$/, ""))));
            if (CUSTOMER_PROOF.test(n.text) && !unused.length && !/→/.test(n.text)) { const b0 = bl.find((x) => x.id === n.blockId); const generic = /generic|vague|specific/i.test(n.text);
              const concrete = /renewal/.test(p.keyword) ? "For example, a contract that renews on March 1 gets reminders around December 1, December 31 and January 30." : "";
              if (b0 && generic && concrete) { b0.text = `${b0.text.split(/(?<=\.)\s+/)[0]} ${concrete}`; b0.changed = true; }
              n.status = "needs"; n.reply = `${generic && b0 && concrete ? "Made it more specific with a worked date example (in green). " : generic ? "Tell me what feels generic and I'll rewrite it; I only use your product facts. " : ""}For a real example: the ones you have about “${p.keyword}” are already in the page, and I never make one up. If you have another result, reply with it and I'll add it; otherwise resolve this.`; continue; }
            if (CUSTOMER_PROOF.test(n.text) && unused.length) {
              const h = bl.findIndex((b) => b.kind === "h2" && /^What (?!is)|in practice/.test(b.text)); const res = h >= 0 ? bl.slice(h + 1).find((b) => b.kind === "p") : undefined;
              if (res) { const src = s.proofSources.find((x) => x.id === unused[0]!.sourceId)?.label; addExample(s, p, bl, unused[0]!.fact, n.blockId, false, src); n.status = "changed"; n.reply = `Added one of your examples word for word to the customer results section: “${unused[0]!.fact}”`; continue; }
            }
            if (r.status === "changed" || r.status === "differently") {
              const b = bl.find((x) => x.id === n.blockId);
              const next = b ? rewriteFor(b.text, n.text, r.status, unused) : "";
              if (b && next !== b.text) { b.text = next; b.changed = true; }
              // Nothing to change: say so, never "shortened it" over the same text.
              else if (b) { n.status = "nochange"; n.reply = /shorter|shorten|tighter|trim|\bcut\b/i.test(n.text) ? "This part is already as short as it can be without losing what searchers expect. Tell me what to cut and I'll take it out." : "I couldn't change this part as asked without losing what searchers expect. Tell me what to change and I'll do it."; }
            }
          }
        });
        // newVersion adds no version when no text changed: the notes' replies and the chat say so.
        p.round += 1; p.state = "review"; pageLog(p, `Worked through ${sent.length} note${sent.length > 1 ? "s" : ""} · version ${p.versions.length}${current(p).blocks.some((b) => b.changed) ? "" : " (no text changed)"}`);
        notify(s, `Your notes on “${p.keyword}” are done · version ${p.versions.length}`, `/content/${p.id}`); changed = true;
      } else if (p.state === "waiting_claude" && s.connections.claude) { p.state = "writing"; p.t = now(); changed = true; }
    }
    return changed;
  });
}
export { engineTick };
