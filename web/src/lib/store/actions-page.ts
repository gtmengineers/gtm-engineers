// Actions, E. Per page and the editor: proof, notes, flags, versions, approval and publishing, page checks, the content
// audit, the outline.
import { isLive } from "../mode";
import { jobKey } from "../search-live";
import { demoAi, demoPageCheck, demoWeeks } from "../demo-lazy";
import { scoreOwnKeyword } from "../search-kit";
import { uid } from "../uid";
import type { Block, Candidate, Page, SitePage, State } from "../types";
import { now, stamp, store, today } from "./state";
import { current, findPage, newVersion, notify, openRed, pageLog, pagePath, redate, repurposeDrafts, settleAsk, toPage } from "./page-kit";
import { searchFor } from "../page-review";
import { isPublishing, isSiteKind, publishLive, publishNow } from "./publish";
import { addExample, openLivePage, recheck } from "./drafts";
import { ensureJob, marketOf, startLiveAudit } from "./live-jobs";
import { isArticlePath, leftoverLine, leftovers, pathOf } from "../article";
import { folderOf } from "./articles";

export const pageActions = {
  // E. Per page
  excludeSerp(pageId: string, url: string) {
    store.set((s) => { const p = findPage(s, pageId); const r = p.research?.serp.find((x) => x.url === url); if (!r || !p.research) return; r.excluded = !r.excluded; const kept = p.research.serp.filter((x) => x.readable && !x.excluded).slice(0, 5).map((x) => x.words).sort((a, b) => a - b); if (kept.length) p.research.wordRange = [Math.round(kept[0]! * 0.95 / 10) * 10, Math.round(kept[kept.length - 1]! * 1.02 / 10) * 10]; });
  },
  answerProof(pageId: string, fact: string | null) {
    store.set((s) => {
      const p = findPage(s, pageId);
      if (fact) { const id = uid(); s.proofSources.push({ id, kind: "text", label: "Added for this page", status: "read" }); const item = { id: uid(), sourceId: id, fact, type: "case study" as const, date: today().slice(0, 7), topics: [p.keyword] }; s.proof.push(item); p.proofIds.push(item.id); p.askProof = "answered"; pageLog(p, "You added proof"); }
      else { p.askProof = "skipped"; p.level = Math.max(1, p.level - 1) as Page["level"]; pageLog(p, "Skipped first-hand proof"); }
      p.state = "writing"; p.t = now();
    });
  },
  useProofItem(pageId: string, itemId: string) {
    store.set((s) => { const p = findPage(s, pageId); const it = s.proof.find((x) => x.id === itemId); if (!it) return; p.proofIds.push(itemId); p.askProof = "answered"; p.state = "writing"; p.t = now(); pageLog(p, `You picked an example: ${it.fact.slice(0, 50)}…`); });
  },
  answerExampleFlag(pageId: string, flagId: string, fact: string) {
    store.set((s) => { const p = findPage(s, pageId); const clean = fact.trim(); addExample(s, p, current(p).blocks, clean, p.flags.find((f) => f.id === flagId)?.blockId, true); const f = p.flags.find((x) => x.id === flagId); if (f) f.state = "fixed"; pageLog(p, "You added a customer example"); });
  },
  removePlaceholder(pageId: string, flagId: string) {
    store.set((s) => { const p = findPage(s, pageId); const f = p.flags.find((x) => x.id === flagId); if (!f) return; const bl = current(p).blocks; const i = bl.findIndex((b) => b.id === f.blockId); if (i >= 0) { const h = bl[i - 1]; bl.splice(i, 1); if (h?.kind === "h2") bl.splice(i - 1, 1); } f.state = "fixed"; pageLog(p, "Removed the customer-result section"); });
  },
  addNote(pageId: string, text: string, blockId?: string, quote?: string) {
    store.set((s) => { const p = findPage(s, pageId); p.notes.push({ id: uid(), n: p.notes.filter((n) => n.round === p.round).length + 1, round: p.round, blockId, quote, text, status: "draft" }); });
  },
  removeNote(pageId: string, id: string) { store.set((s) => { const p = findPage(s, pageId); p.notes = p.notes.filter((n) => n.id !== id); }); },
  sendNotes(pageId: string) {
    store.set((s) => { const p = findPage(s, pageId); const draft = p.notes.filter((n) => n.status === "draft"); if (!draft.length) return; draft.forEach((n) => (n.status = "sent")); p.state = "changes"; p.t = now(); pageLog(p, `You sent ${draft.length} note${draft.length > 1 ? "s" : ""}`); });
  },
  reopenNote(pageId: string, id: string) { store.set((s) => { const p = findPage(s, pageId); const n = p.notes.find((x) => x.id === id); if (n) { n.status = "draft"; n.round = p.round; n.reply = undefined; } }); },
  forceNote(pageId: string, id: string) {
    store.set((s) => { const p = findPage(s, pageId); const n = p.notes.find((x) => x.id === id); if (!n) return; newVersion(p, "claude", (bl) => { const i = bl.findIndex((b) => b.id === n.blockId); if (i >= 0) bl.splice(i, 1); }); n.status = "changed"; n.reply = "Removed, as you asked."; pageLog(p, "Removed a part you asked to remove"); });
  },
  answerNeeds(pageId: string, id: string, answer: string) {
    store.set((s) => { const p = findPage(s, pageId); const n = p.notes.find((x) => x.id === id); if (!n) return; n.status = "draft"; n.text = `${n.text} → ${answer}`; n.round = p.round; n.reply = undefined; });
  },
  fixFlag(pageId: string, flagId: string) {
    store.set((s) => { const p = findPage(s, pageId); const f = p.flags.find((x) => x.id === flagId); if (!f) return; const b = current(p).blocks.find((x) => x.id === f.blockId); if (b) { b.text = f.fix; b.changed = true; } f.state = "fixed"; recheck(s, p, f.blockId); pageLog(p, `Fixed: ${f.kind}`); });
  },
  dismissFlag(pageId: string, flagId: string, reason: string) {
    store.set((s) => { const p = findPage(s, pageId); const f = p.flags.find((x) => x.id === flagId); if (!f) return; f.state = "dismissed"; f.reason = reason; pageLog(p, `Dismissed “${f.kind}”: ${reason}`); });
  },
  editBlock(pageId: string, blockId: string, text: string) {
    store.set((s) => { const p = findPage(s, pageId); const cb = current(p).blocks.find((b) => b.id === blockId); if (!cb || cb.text === text) return; cb.text = text; cb.changed = false; p.flags.forEach((f) => { if (f.blockId === blockId && f.state === "open" && f.level === "amber") f.state = "fixed"; }); pageLog(p, "You edited the draft"); });
  },
  /** An image block's picture, or null to take it off. */
  setBlockImage(pageId: string, blockId: string, img: Block["img"] | null) {
    store.set((s) => { const p = findPage(s, pageId); const cb = current(p).blocks.find((b) => b.id === blockId); if (!cb) return; if (img) cb.img = img; else delete cb.img; cb.changed = false; pageLog(p, img ? `Image ${img.by === "made" ? "made" : "added"}: ${img.alt.slice(0, 60)}` : "Image removed"); });
  },
  restoreVersion(pageId: string, v: number) {
    store.set((s) => { const p = findPage(s, pageId); const old = p.versions.find((x) => x.v === v); if (!old) return; p.versions.push({ v: p.versions.length + 1, at: stamp(), blocks: structuredClone(old.blocks), by: "you" }); pageLog(p, `Restored version ${v}`); });
  },
  changeAngle(pageId: string, angle: string) {
    store.set((s) => { const p = findPage(s, pageId); if (!p.outline) return; p.outline.angle = angle; p.state = "writing"; p.t = now(); pageLog(p, "You changed the angle: rewriting"); });
  },
  setMeta(pageId: string, meta: string) { store.set((s) => { const o = findPage(s, pageId).outline; if (o) o.meta = meta; }); },
  pickTitle(pageId: string, title: string) {
    store.set((s) => { const p = findPage(s, pageId); if (!p.outline) return; p.outline.title = title; const h = current(p).blocks.find((b) => b.kind === "h1"); if (h) h.text = title; });
  },
  linkIn(pageId: string, i: number, yes: boolean) { store.set((s) => { const p = findPage(s, pageId); const l = p.outline?.linksIn[i]; if (l) l.accepted = yes; }); },
  /** "Ask a teammate": emails them a link to approve the outline or the draft (live; the demo pretends).
   *  Again with the same person is Remind (once an hour). `me`: who's asking, so their approval doesn't note itself. */
  async askTeammate(pageId: string, what: "outline" | "draft", email: string, me?: string) {
    const to = email.trim().toLowerCase(); if (!to.includes("@")) return;
    const s0 = store.get(); const p0 = s0.pages.find((x) => x.id === pageId); if (!p0) return;
    const remind = p0.ask?.what === what && p0.ask.email === to && !p0.ask.error;
    const title = p0.outline?.title ?? p0.planTitle ?? p0.keyword;
    store.set((s) => { const p = findPage(s, pageId); p.ask = { what, email: to, sentAt: p.ask?.email === to ? p.ask.sentAt : new Date().toISOString(), by: me, sending: true }; if (what === "draft") p.reviewer = to; });
    let r: { ok: boolean; sentAt?: string; invited?: boolean; error?: string; nextAt?: string };
    if (!isLive()) r = { ok: true, sentAt: new Date().toISOString(), invited: !(s0.members ?? []).some((m) => m.email.toLowerCase() === to) };
    else r = await fetch("/api/search/review-ask", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ pageId, what, email: to, title }) })
      .then((x) => x.json()).catch(() => ({ ok: false, error: "You're offline. Try again in a minute." }));
    store.set((s) => {
      const p = findPage(s, pageId);
      // Not sent at all (too soon to remind, not allowed): the last ask stands, with the reason.
      if (!r.ok) { if (p0.ask && remind) p.ask = { ...p0.ask }; else p.ask = { what, email: to, sentAt: new Date().toISOString(), by: me, error: r.error ?? "The email didn't go out" }; s.toast = { at: now(), text: r.error ?? "The email didn't go out" }; return; }
      p.ask = { what, email: to, sentAt: r.sentAt ?? new Date().toISOString(), by: me, ...(r.invited ? { invited: true } : {}), ...(r.error ? { error: r.error } : {}) };
      if (r.error) { pageLog(p, `Email to ${to} didn't go out: ${r.error}`); return; }
      pageLog(p, `${remind ? "Reminded" : "Asked"} ${to} to approve the ${what}${r.invited ? " (invited to the team)" : ""}`);
      s.toast = { at: now(), text: `${remind ? "Reminder sent" : "Sent"} to ${to}${r.invited ? " · they're invited to the team" : ""}` };
    });
  },
  /** Take the ask back (approve it yourself, or pick someone else). */
  cancelAsk(pageId: string) { store.set((s) => { const p = findPage(s, pageId); if (p.ask) pageLog(p, `Stopped waiting for ${p.ask.email}`); delete p.ask; }); },
  /** "Which GTM do you mean?". The meaning the top results already have: the brief stands. Another one: the
   *  brief is made again for the spelled-out search ("how go-to-market works"); the keyword stays as it is. */
  pickMeaning(pageId: string, label: string) {
    store.set((s) => {
      const p = findPage(s, pageId); const m = p.research?.meaning; if (!m) return;
      p.meaning = { term: m.term, label, not: m.options.map((o) => o.label).filter((l) => l !== label) };
      if (label === m.top) { pageLog(p, `“${m.term}” means ${label} here`); p.t = now(); return; }
      p.searchAs = searchFor(p.keyword, m.term, label);
      delete p.research; delete p.outline; p.briefOk = false; p.t = now();
      if (s.jobs) { delete s.jobs[jobKey("research", p.id)]; delete s.jobs[jobKey("outline", p.id)]; }
      pageLog(p, `“${m.term}” means ${label} here · rewriting the brief for “${p.searchAs}”`);
    });
  },
  writeYourself(pageId: string) { store.set((s) => { const p = findPage(s, pageId); pageLog(p, "You chose to write it yourself"); }); },
  /**: the person confirmed this rewrite replaces their live article (or the page they picked). */
  confirmReplace(pageId: string, ok: boolean) { store.set((s) => { const p = findPage(s, pageId); if (p.action !== "improve" || !p.url) return; p.replaceOk = ok || undefined; pageLog(p, ok ? `You confirmed it replaces your ${p.rewriteOk ? "page" : "article"} at ${p.url}` : "Replacing the live article unticked"); }); },
  approvePage(pageId: string, by?: string) {
    store.set((s) => {
      const p = findPage(s, pageId); if (openRed(p) > 0) return;
      // never approved with a blank or leftover filler in it (the button says so; this is the backstop).
      if (p.action === "improve" && p.url && !p.replaceOk) { s.toast = { at: now(), href: `/content/${p.id}`, text: `Tick “Replace my ${p.rewriteOk ? "page" : "article"} at ${p.url}” first` }; return; }
      const left = leftovers(current(p).blocks); if (left.length) { s.toast = { at: now(), href: `/content/${p.id}`, text: `${left.length} to fix before approving: ${leftoverLine(left[0]!)}` }; return; }
      p.state = "approved"; settleAsk(s, p, "draft", by); pageLog(p, by ? `Approved for publishing by ${by}` : "Approved for publishing");
      if (!p.repurpose?.length) { p.repurpose = repurposeDrafts(p, s.context?.site); pageLog(p, "Ready to repurpose: LinkedIn post, carousel, short video, newsletter section"); }
      const target = s.connections.publish?.kind ?? "export";
      // Live: approving opens the real pull request or creates the Webflow item.
      if (isLive() && isSiteKind(target)) { publishLive(s, p, target); return; }
      if (target === "github") { p.state = "pr"; if (s.connections.publish?.merger) notify(s, `Asked ${s.connections.publish.merger} to merge “${p.keyword}”`, `/content/${p.id}`); p.publish = { kind: "github", prUrl: `https://github.com/${s.connections.publish?.repo ?? "you/site"}/pull/${40 + p.order}`, prOpenedAt: now() }; pageLog(p, "Pull request opened"); }
      // Webflow publishes the item live; WordPress keeps the draft they publish there.
      else if (target === "webflow") publishNow(s, p, "webflow");
      else if (target === "wordpress") demoDraftSaved(s, p);
      else { p.publish = { kind: "export" }; }
    });
  },
  /** Live: try publishing again after an error (same target as approving). */
  publishAgain(pageId: string) { store.set((s) => { const p = findPage(s, pageId); const k = s.connections.publish?.kind; if (p.state === "approved" && isSiteKind(k) && !isPublishing(p)) publishLive(s, p, k); }); },
  exported(pageId: string) { store.set((s) => { const p = findPage(s, pageId); p.publish = { ...(p.publish ?? { kind: "export" }), kind: "export", downloaded: true } as Page["publish"]; pageLog(p, "Downloaded"); }); },
  markLive(pageId: string, url: string) { store.set((s) => { const p = findPage(s, pageId); p.publish = { ...(p.publish ?? { kind: "export" }), checking: url, checkError: undefined };
    // Live: the page is read on their site for real; the demo pretends.
    if (isLive()) { if (s.jobs?.[jobKey("check_live", pageId)]) delete s.jobs[jobKey("check_live", pageId)]; ensureJob(s, "check_live", pageId, () => ({ url, site: s.context?.site ?? "", title: p.outline?.title ?? p.keyword, pageId })); }
    else s.pending.push({ kind: "checkLive", due: now() + 2000, data: { pageId, url } }); }); },
  /** Approve without a publish place yet (live: GitHub picked but no repository or folder): approved for download and
   *  copy (the page then shows the export steps), the same repurpose drafts as approving. */
  approveAsDownload(pageId: string, by?: string) {
    store.set((s) => {
      const p = findPage(s, pageId); if (openRed(p) > 0 || leftovers(current(p).blocks).length) return;
      p.state = "approved"; p.publish = { kind: "export", chose: true }; settleAsk(s, p, "draft", by); pageLog(p, "Approved for download");
      if (!p.repurpose?.length) { p.repurpose = repurposeDrafts(p, s.context?.site); pageLog(p, "Ready to repurpose: LinkedIn post, carousel, short video, newsletter section"); }
    });
  },
  switchToExport(pageId: string) { store.set((s) => { const p = findPage(s, pageId); p.state = "approved"; p.publish = { kind: "export", chose: true }; pageLog(p, "Switched to download instead of the pull request"); }); },
  /** A page approved before the site was connected, or set to download, goes to the site after all:
   * GitHub → the page file and a pull request; Webflow → the CMS item, live; WordPress → a draft post.
   */
  publishToSite(pageId: string) { store.set((s) => { const p = findPage(s, pageId); const k = s.connections.publish?.kind; if (p.state !== "approved" || !isSiteKind(k) || isPublishing(p)) return;
    if (isLive()) { publishLive(s, p, k); return; }
    if (k === "github") { p.state = "pr"; p.publish = { kind: "github", prUrl: `https://github.com/${s.connections.publish?.repo ?? "you/site"}/pull/${40 + p.order}`, prOpenedAt: now() }; pageLog(p, "Pull request opened"); }
    else if (k === "webflow") publishNow(s, p, "webflow");
    else demoDraftSaved(s, p); }); },
  prMerged(pageId: string) { store.set((s) => publishNow(s, findPage(s, pageId), "github")); },
  // A refresh reads the top 10 again (the research was kept), then a new outline and draft.
  refreshPage(pageId: string) { store.set((s) => { const p = findPage(s, pageId); p.state = "researching"; p.refresh = true; p.research = undefined; p.outline = undefined; p.briefOk = undefined; p.t = now(); pageLog(p, "Refresh started: reading the top 10 again"); }); },
  setReviewSeen(id: string) { store.set((s) => { s.notifs.forEach((n) => { if (n.href.includes(id)) n.read = true; }); }); },
  readAll() { store.set((s) => { s.notifs.forEach((n) => (n.read = true)); }); },
  advanceWeek() {
    store.set((s) => {
      s.dayOffset = (s.dayOffset ?? 0) + 7;
      s.pages.filter((p) => ["researching", "writing", "changes"].includes(p.state)).forEach((p) => { p.t = 0; });
      s.pages.filter((p) => p.state === "published" && p.results && !isLive()).forEach((p) => {
        const all = demoWeeks(p.action === "improve" ? p.position ?? null : null, p.volume + (p.related?.length ?? 0) * 90); const r = p.results!;
        if (r.weeks.length < all.length) r.weeks.push(all[r.weeks.length]!);
        r.ai = demoAi(s.prompts.map((x) => x.id));
        pageLog(p, `Weekly check: ${r.weeks.at(-1)?.position ? `#${r.weeks.at(-1)!.position}` : "not in the top 100 yet"}`);
      });
    });
  },
  // Editor: which top pages set the targets, blocks you add or remove, Claude's optimize edits, links, share.
  setBasis(pageId: string, top: 3 | 5 | 10) { store.set((s) => { const p = findPage(s, pageId); p.basisTop = top; pageLog(p, `Targets now from the top ${top} pages`); }); },
  insertBlock(pageId: string, afterId: string, kind: Block["kind"], text: string) { store.set((s) => { const bl = current(findPage(s, pageId)).blocks; const i = bl.findIndex((b) => b.id === afterId); bl.splice(i + 1, 0, { id: uid(), kind, text }); }); },
  /** The customer says yes to naming these competitors in this page. */
  okCompetitors(pageId: string, names: string[]) { store.set((s) => { const p = findPage(s, pageId); p.competitorsOk = [...new Set([...(p.competitorsOk ?? []), ...names.map((x) => x.toLowerCase())])]; pageLog(p, `You said yes to naming ${names.join(", ")}`); }); },
  /** Turn a block into a heading or back into a paragraph (the editor's floating toolbar). */
  setBlockKind(pageId: string, blockId: string, kind: "h2" | "p" | "list") { store.set((s) => { const p = findPage(s, pageId); const b = current(p).blocks.find((x) => x.id === blockId); if (!b || b.kind === "h1" || b.kind === kind) return; b.kind = kind; b.changed = true; pageLog(p, kind === "h2" ? "Made a paragraph a heading" : "Changed a block's type"); }); },
  deleteBlock(pageId: string, blockId: string) { store.set((s) => { const p = findPage(s, pageId); const bl = current(p).blocks; const i = bl.findIndex((b) => b.id === blockId); if (i > 0) bl.splice(i, 1); p.flags = p.flags.filter((f) => f.blockId !== blockId || f.state !== "open"); }); },
  applyEdits(pageId: string, edits: { blockId: string; text: string }[], what: string) {
    store.set((s) => { const p = findPage(s, pageId); if (!edits.length) return; newVersion(p, "claude", (bl) => { edits.forEach((e) => { const b = bl.find((x) => x.id === e.blockId); if (b) { b.text = e.text; b.changed = true; } }); }); pageLog(p, `Claude optimized the draft: ${what} · version ${p.versions.length}`); });
  },
  placeLinks(pageId: string, urls: string[]) {
    store.set((s) => { const p = findPage(s, pageId); const o = p.outline; if (!o) return; const text = current(p).blocks.filter((b) => !b.text.startsWith("Related: ")).map((b) => b.text).join("\n").toLowerCase(); o.linksOut.forEach((l) => { if (urls.includes(l.url) && text.includes(l.anchor.toLowerCase())) l.placed = true; }); });
  },
  unplaceLink(pageId: string, url: string) { store.set((s) => { const l = findPage(s, pageId).outline?.linksOut.find((x) => x.url === url); if (l) l.placed = false; }); },
  share(pageId: string) { store.set((s) => { const p = findPage(s, pageId); if (!p.shareId) { p.shareId = uid(); pageLog(p, "Share link created (view and comment)"); } }); },
  runPageCheck(url: string, keyword: string, id?: string) {
    let out = id ?? "";
    store.set((s) => {
      const u = url.trim().replace(/^(https?:\/\/)?(www\.)?[a-z0-9-]+(\.[a-z0-9-]+)+(?=\/|$)/i, "").replace(/\/$/, "") || "/";
      s.pageChecks ??= [];
      const existing = id ? s.pageChecks.find((x) => x.id === id) : undefined;
      if (isLive()) {
        // Live: a page_check job; the row shows as running until the result lands.
        if (existing) existing.state = "running";
        else { out = uid(); s.pageChecks.unshift({ id: out, url: u, keyword: keyword.trim().toLowerCase(), state: "running", score: 0, topAvg: 0, words: { body: 0, headings: 0, paragraphs: 0, bold: 0 }, wordRange: [0, 0], terms: [], exact: { title: 0, h1: 0, body: 0, range: [0, 0] }, partial: { body: 0, range: [0, 0] }, structure: { h1: 0, h2: 0, h2Range: [0, 0], images: 0, imageRange: [0, 0], missingAlt: 0 }, titleLength: 0, metaLength: 0, linkIdeas: [], ttfb: 0, load: 0 }); }
        const cid = existing?.id ?? out; if (s.jobs?.[jobKey("page_check", cid)]) delete s.jobs[jobKey("page_check", cid)];
        ensureJob(s, "page_check", cid, () => ({ url: u, keyword: keyword.trim().toLowerCase(), market: marketOf(s), site: s.context?.site ?? "", company: s.context?.company ?? "", offerings: s.context?.offerings ?? [] }));
        return;
      }
      if (existing) { existing.state = "running"; } else { out = uid(); s.pageChecks.unshift({ ...demoPageCheck(u, keyword.trim().toLowerCase()), id: out, state: "running" }); }
      s.pending.push({ kind: "pageCheck", due: now() + 3000, data: { id: out } });
    });
    return out;
  },
  /** Demo: a Tools run (SERP analysis or keyword research) that finishes on the engine tick, so it carries on when you leave the page. */
  runTool(kind: "serp" | "keywords", ref: string) {
    let out = "";
    store.set((s) => {
      s.toolRuns = (s.toolRuns ?? []).filter((r) => !(r.kind === kind && r.ref === ref));
      out = uid(); s.toolRuns.unshift({ id: out, kind, ref, state: "running", startedAt: new Date().toISOString() });
      s.toolRuns = s.toolRuns.slice(0, 30);
      s.pending.push({ kind: "toolRun", due: now() + (kind === "serp" ? 8000 : 3000), data: { id: out } });
    });
    return out;
  },
  sharePageCheck(id: string) { store.set((s) => { const c = s.pageChecks?.find((x) => x.id === id); if (c && !c.shareId) c.shareId = uid(); }); },
  setGoal(pct: number, months: 1 | 3, from: number) { store.set((s) => { s.trafficGoal = pct ? { pct, months, from, set: today() } : undefined; }); },
  /** Live: the content audit runs as a job on the server; its pages are kept here so Optimize can use them. */
  setAuditPages(pages: SitePage[], ranAt: string) { store.set((s) => { s.audit = { state: "done", ranAt, pages }; }); },
  /** Live: a keyword from Keyword research with its real numbers, unless it's already there. */
  addCandidate(c: Candidate & { inPlan?: boolean }) { store.set((s) => { const { inPlan: _x, ...k } = c; if (!s.candidates.some((x) => x.keyword === k.keyword)) s.candidates.unshift({ ...k, section: "new", ticked: false, why: k.why || "Added by you" }); }); },
  runAudit() { store.set((s) => { if (isLive()) { startLiveAudit(s); return; } s.audit = { state: "running", pages: s.audit?.pages ?? [] }; s.pending.push({ kind: "audit", due: now() + 4000, data: {} }); }); },
  /** "Improve this page" from the Content Audit: the page joins the plan as a rewrite and goes through the same brief → draft → review. */
  /** Optimize: open = the live page goes straight into the editor with its Content Score; otherwise it's planned. */
  /** Content audit: switch a suggestion on/off, set notes for Claude, or skip a page. */
  setAuditChoice(url: string, patch: { toggle?: string; notes?: string; skipped?: boolean }) {
    store.set((s) => {
      const all = (s.auditChoices ??= {}); const c = (all[url] ??= { off: [], notes: "" });
      if (patch.toggle) c.off = c.off.includes(patch.toggle) ? c.off.filter((x) => x !== patch.toggle) : [...c.off, patch.toggle];
      if (patch.notes !== undefined) c.notes = patch.notes;
      if (patch.skipped !== undefined) c.skipped = patch.skipped;
    });
  },
  improveFromAudit(url: string, open = false, plan?: { changes: string[]; notes: string }, rewrite = false) {
    let id = "";
    // Only the changes left switched on, plus the notes, go to Claude with the rewrite.
    const brief = plan ? [`Make only these changes:`, ...plan.changes.map((c) => `- ${c}`), ...(plan.notes.trim() ? [`Notes: ${plan.notes.trim()}`] : [])].join("\n") : undefined;
    store.set((s) => {
      const sp = s.audit?.pages.find((x) => x.url === url); if (!sp || sp.unscored) return;
      // a service, product or company page gets a supporting article (a new page on the same search that links
      // to it) unless the person picked rewriting the page itself. Every rewrite is confirmed before it goes out.
      const article = isArticlePath(url, folderOf(s));
      if (!article && !rewrite) {
        const path = pathOf(url) || url;
        const had = s.pages.find((x) => x.linksTo === path && x.keyword === sp.keyword && x.state !== "stopped"); if (had) { id = had.id; return; }
        const c = scoreOwnKeyword(sp.keyword);
        Object.assign(c, { volume: sp.volume, action: "new", linksTo: path, position: undefined, mine: false, ranks: { ...c.ranks, you: null }, why: `A supporting article for your ${path} page, which scores ${sp.score} against ${sp.topAvg} for the top pages${sp.position ? ` and ranks #${sp.position}` : ""}. Your page stays as it is.` });
        const np = toPage(c, Math.max(0, ...s.pages.map((x) => x.order)) + 1, ""); np.log = [{ at: stamp(), text: `Added as a supporting article: a new page that links to ${path}` }];
        s.pages.push(np); redate(s); id = np.id;
        if (open && isLive()) { np.go = true; s.toast = { at: now(), href: `/content/${np.id}`, text: `Started a new article that links to ${path}: research, then an outline for your OK.` }; return; }
        s.toast = { at: now(), href: "/board", text: `Added a new article that links to ${path} to your plan. Your page stays as it is.` };
        return;
      }
      const existing = s.pages.find((x) => x.url === url && x.action === "improve" && x.state !== "stopped"); if (existing) { id = existing.id; if (!article) existing.rewriteOk = true; if (brief) existing.instructions = brief; return; }
      const c = scoreOwnKeyword(sp.keyword);
      Object.assign(c, { volume: sp.volume || c.volume, action: "improve", url, position: sp.position ?? undefined, mine: false, ranks: { ...c.ranks, you: sp.position }, why: `From the Content Audit: Content Score ${sp.score} against ${sp.topAvg} for the top pages${sp.position ? `, ranking #${sp.position}` : ""}.` });
      const np = toPage(c, Math.max(0, ...s.pages.map((x) => x.order)) + 1, ""); np.log = [{ at: stamp(), text: plan ? `Added from the Content Audit · ${plan.changes.length} changes${plan.notes.trim() ? " · with your notes" : ""}` : "Added from the Content Audit" }];
      if (!article) np.rewriteOk = true;
      if (brief) np.instructions = brief;
      s.pages.push(np); redate(s); id = np.id;
      // Live: no demo copy; the rewrite starts now (research, then their AI's draft) and opens in the editor.
      if (open && isLive()) { np.go = true; s.toast = { at: now(), href: `/content/${np.id}`, text: `Started the rewrite of ${url}: research, then your AI's draft for review.` }; return; }
      if (open) { openLivePage(s, np, sp); return; }
      s.toast = { at: now(), href: "/board", text: `Added the rewrite of ${url} to your plan. It starts ${new Date(np.due).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" })}: brief, Claude's draft, your review, then it replaces the page.` };
    });
    return id;
  },
  // The outline can be changed until Claude starts writing; the draft follows it.
  outlineMove(pageId: string, i: number, d: -1 | 1) { store.set((s) => { const o = findPage(s, pageId).outline; if (!o) return; const j = i + d; if (j < 0 || j >= o.sections.length) return; const [x] = o.sections.splice(i, 1); o.sections.splice(j, 0, x!); }); },
  outlineRemove(pageId: string, i: number) { store.set((s) => { const p = findPage(s, pageId); const o = p.outline; if (!o) return; const [x] = o.sections.splice(i, 1); if (x) pageLog(p, `Outline: removed “${x.h}”`); }); },
  outlineRename(pageId: string, i: number, h: string) { store.set((s) => { const p = findPage(s, pageId); const x = p.outline?.sections[i]; if (!x || !h.trim() || x.h === h) return; const was = x.h; if (!x.orig) x.orig = x.h; x.h = h; pageLog(p, `Outline: renamed “${was}” to “${h}”`); }); },
  outlineAdd(pageId: string, h: string, question: string) { store.set((s) => { const p = findPage(s, pageId); const o = p.outline; if (!o || o.sections.some((x) => x.h === h)) return; const faq = o.sections.findIndex((x) => x.h === "FAQ"); o.sections.splice(faq >= 0 ? faq : o.sections.length, 0, { h, question: question || h, tag: "ours", terms: [], block: "paragraph", added: true }); pageLog(p, `Outline: added “${h}”`); }); },
};

/** Demo: WordPress gets a draft post, like live — they publish it in WordPress, then check it's live. Webflow does
 *  not come here: it publishes live (publishNow), as it does on their real site. */
function demoDraftSaved(s: State, p: Page) {
  p.publish = { kind: "wordpress", itemId: `demo-${p.id}`, liveGuess: `https://${s.context?.site ?? "yoursite.com"}${pagePath(p, s.connections)}` };
  pageLog(p, "Saved as a draft in WordPress");
}
