// Actions, C–D: keyword research and review, the content plan and the Board.
import { asksToName } from "../page-review";
import { keywordTitle } from "../keyword-title";
import { scoreOwnKeyword } from "../search-kit";
import { uid } from "../uid";
import type { State } from "../types";
import { now, stamp, store, today } from "./state";
import { dueFor, findPage, pageLog, redate, settleAsk, toPage } from "./page-kit";
import { needsMeaning } from "../page-review";
import { checkRow, notesFor, NOT_WRITTEN, ownPath, TYPE_KIND, TYPE_LABEL, type ImportRow } from "../plan-import";
import { keywordKey } from "@/lib/keyword-title";

/** The reason on ideas you hid yourself (Recommendations › Not relevant); they stay hidden when the plan refreshes. */
export const NOT_RELEVANT = "You marked it not relevant";

export const planActions = {
  /** Hide ideas from Recommendations (candidate ids, or a demo idea's keyword). */
  notRelevant(keys: string[]) {
    store.set((s) => { for (const k of keys) { const c = s.candidates.find((x) => x.id === k);
      if (c) { if (c.section !== "notfor") c.was = c.section; c.section = "notfor"; c.ticked = false; c.notForReason = NOT_RELEVANT; }
      else s.hiddenIdeas = [...new Set([...(s.hiddenIdeas ?? []), k])]; } });
  },
  closePlanSources() { store.set((s) => { if (s.planSources) s.planSources.closed = true; }); },
  relevantAgain(key: string) {
    store.set((s) => { const c = s.candidates.find((x) => x.id === key);
      if (c) { c.section = c.was ?? "new"; c.was = undefined; c.notForReason = undefined; }
      else s.hiddenIdeas = (s.hiddenIdeas ?? []).filter((k) => k !== key); });
  },
  // C. Keyword research: map → competition → pages
  setKwStep(step: State["kwStep"]) { store.set((s) => { s.kwStep = step; }); },
  toggleTopic(id: string) { store.set((s) => { const t = s.topics.find((x) => x.id === id); if (!t) return; t.on = !t.on; s.candidates.forEach((c) => { if (c.topic === id && !t.on) c.ticked = false; }); }); },
  addTopic(name: string) {
    store.set((s) => {
      const id = `t-${uid()}`; s.topics.push({ id, name: name.trim(), offering: "Added by you", why: "You added this topic.", on: true, mine: true });
      const k = name.trim().toLowerCase();
      const c = scoreOwnKeyword(k); c.topic = id; c.why = "From the topic you added. We'll find more searches in it on the next research run.";
      s.candidates.push(c);
    });
  },
  addFromCompetitor(keyword: string, topic: string, volume: number, kd: number, who: string, pos: number, fit: 0 | 1 | 2 | 3) {
    store.set((s) => {
      if (s.candidates.some((c) => c.keyword === keyword)) return;
      const c = scoreOwnKeyword(keyword);
      Object.assign(c, { topic, volume, tp: Math.round(volume * 2.2), kd, bp: fit, mine: false, ticked: fit >= 2, section: fit >= 2 ? "new" : "later", gap: "missing",
        ranks: { ...c.ranks, you: null, [who]: pos }, why: `Found on ${who}: they rank #${pos} and it isn't in your map. You don't rank.` });
      s.candidates.push(c);
      const t = s.topics.find((x) => x.id === topic); if (t) t.on = true;
    });
  },
  // C. Keyword review
  tick(id: string) { store.set((s) => { const c = s.candidates.find((x) => x.id === id); if (c && c.section !== "notfor") c.ticked = !c.ticked; }); },
  changeMain(id: string, keyword: string) {
    store.set((s) => { const c = s.candidates.find((x) => x.id === id); if (!c) return; c.related = [c.keyword, ...c.related.filter((r) => r !== keyword)]; c.keyword = keyword; c.volume = Math.round(c.volume * 0.7); });
  },
  split(id: string, keyword: string) {
    store.set((s) => { const c = s.candidates.find((x) => x.id === id); if (!c) return; c.related = c.related.filter((r) => r !== keyword); const n = { ...scoreOwnKeyword(keyword), bp: c.bp, why: `Split out of “${c.keyword}”`, mine: false }; s.candidates.splice(s.candidates.indexOf(c) + 1, 0, n); });
  },
  merge(id: string, intoId: string) {
    store.set((s) => { const a = s.candidates.find((x) => x.id === id); const b = s.candidates.find((x) => x.id === intoId); if (!a || !b) return; b.related = [...b.related, a.keyword, ...a.related]; b.tp += Math.round(a.tp / 2); s.candidates = s.candidates.filter((x) => x.id !== id); });
  },
  addOwnKeyword(keyword: string) { store.set((s) => { if (keyword.trim()) s.candidates.unshift(scoreOwnKeyword(keyword)); }); },
  notFor(id: string, reason: string, asRule: boolean) {
    store.set((s) => {
      const c = s.candidates.find((x) => x.id === id); if (!c) return;
      c.section = "notfor"; c.ticked = false; c.notForReason = reason || "You said it's not for you";
      if (asRule && reason) s.rules.push(`Not for us: ${reason}`);
    });
  },
  bringBack(id: string) { store.set((s) => { const c = s.candidates.find((x) => x.id === id); if (c) { c.section = "new"; c.notForReason = undefined; } }); },
  addKeywordNote(text: string, candidateId?: string) {
    store.set((s) => { const c = candidateId ? s.candidates.find((x) => x.id === candidateId) : undefined; s.keywordNotes.push({ id: uid(), n: s.keywordNotes.filter((n) => n.round === s.keywordRound).length + 1, round: s.keywordRound, blockId: candidateId, quote: c?.keyword, text, status: "draft" }); });
  },
  removeKeywordNote(id: string) { store.set((s) => { s.keywordNotes = s.keywordNotes.filter((n) => n.id !== id); }); },
  sendKeywordNotes() {
    store.set((s) => { s.keywordNotes.forEach((n) => { if (n.status === "draft") n.status = "sent"; }); s.pending.push({ kind: "keywordNotes", due: now() + 1800, data: {} }); });
  },
  answerKeywordNote(id: string, answer: string) {
    store.set((s) => { const n = s.keywordNotes.find((x) => x.id === id); if (!n) return; n.status = "changed"; n.reply = /guide|how/i.test(answer) ? "Kept to guides: no new comparison pages, and future suggestions lean to how-tos." : `Got it: ${answer}.`; n.ruleOffered = true; n.text = `${n.text} → ${answer}`; });
  },
  noteOk(id: string) { store.set((s) => { const n = s.keywordNotes.find((x) => x.id === id) ?? s.pages.flatMap((p) => p.notes).find((x) => x.id === id); if (n) n.status = "ok"; }); },
  makeRule(text: string) { store.set((s) => { if (!s.rules.includes(text)) s.rules.push(text); s.keywordNotes.forEach((n) => { if (n.text === text) n.ruleOffered = false; }); s.pages.forEach((p) => p.notes.forEach((n) => { if (n.text === text) n.ruleOffered = false; })); }); },
  /** "+ New content": one keyword, a content type, context, and who writes. Starts right away. */
  newContent(o: { keyword: string; template: string; folder?: string; instructions?: string; sourceUrls?: string[]; selfWrite: boolean; market?: { country: string; language: string }; from?: string }) {
    let id = "";
    store.set((s) => {
      const k = o.keyword.trim().toLowerCase();
      const c = s.candidates.find((x) => x.keyword === k) ?? scoreOwnKeyword(k);
      s.candidates = s.candidates.filter((x) => x.keyword !== k);
      const np = toPage(c, Math.min(0, ...s.pages.map((x) => x.order)) - 1, today());
      Object.assign(np, { template: o.template, folder: o.folder || undefined, instructions: o.instructions || undefined, sourceUrls: o.sourceUrls?.filter(Boolean), selfWrite: o.selfWrite, market: o.market && (o.market.country !== s.context?.country || o.market.language !== s.context?.language) ? o.market : undefined, state: "researching", t: now(), startedOn: today() });
      // A competitor they typed themselves is their yes to name it.
      const names = s.competitors.map((x) => (x.domain.replace(/^www\./, "").split(".")[0] ?? "").toLowerCase()).filter((n) => n.length >= 3 && asksToName(`${k}\n${o.instructions ?? ""}`, n));
      if (names.length) np.competitorsOk = names;
      np.log = [{ at: stamp(), text: `Created ${o.from ?? "in the Content Editor"} · ${o.template} · ${o.selfWrite ? "you write it" : "your AI writes it"}` }];
      s.pages.push(np); id = np.id; redate(s);
    });
    return id;
  },
  /** "Plan it": these keywords join the content list with dates at the person's pace. Returns the new page ids. */
  /** The candidates for these keywords (Ask AI adds them, then plans them). */
  candidateIds(keywords: string[]): string[] {
    const want = new Set(keywords.map((k) => k.toLowerCase().trim()));
    return store.get().candidates.filter((c) => want.has(c.keyword.toLowerCase())).map((c) => c.id);
  },
  planKeywords(ids: string[]) {
    const out: string[] = [];
    store.set((s) => {
      const taken = new Set(s.pages.filter((p) => p.state !== "stopped").map((p) => keywordKey(p.keyword)));
      const picked = s.candidates.filter((c) => ids.includes(c.id) && !taken.has(keywordKey(c.keyword)) && (taken.add(keywordKey(c.keyword)), true));
      const base = Math.max(-1, ...s.pages.map((p) => p.order)) + 1;
      picked.forEach((c, i) => { const np = toPage(c, base + i, ""); np.log = [{ at: stamp(), text: "Planned from Recommendations" }]; s.pages.push(np); out.push(np.id); });
      s.candidates = s.candidates.filter((c) => !picked.includes(c));
      redate(s);
      const first = s.pages.find((p) => p.id === out[0]);
      if (first) s.toast = { at: now(), text: (out.length > 1 ? `Added ${out.length} to your plan` : `Added “${keywordTitle(first.keyword)}” to your plan`) };
    });
    return out;
  },
  /** A search only competitors win, planned straight from Recommendations or the competitor explorer. */
  planIdea(keyword: string, topic: string, volume: number, kd: number, who: string, pos: number, fit: 0 | 1 | 2 | 3) {
    planActions.addFromCompetitor(keyword, topic, volume, kd, who, pos, fit);
    const c = store.get().candidates.find((x) => x.keyword === keyword);
    return c ? planActions.planKeywords([c.id])[0] : undefined;
  },
  approveKeywords() {
    store.set((s) => {
      const picked = s.candidates.filter((c) => c.ticked && c.section !== "notfor");
      const base = s.pages.length;
      picked.forEach((c, i) => s.pages.push(toPage(c, base + i, dueFor(s, base + i))));
      s.candidates = s.candidates.filter((c) => !c.ticked || c.section === "notfor");
    });
  },

  // D. Board
  move(id: string, dir: -1 | 1) {
    store.set((s) => { const q = s.pages.filter((p) => p.state === "queued").sort((a, b) => a.order - b.order); const i = q.findIndex((p) => p.id === id); const j = i + dir; if (i < 0 || j < 0 || j >= q.length) return; const t = q[i]!.order; q[i]!.order = q[j]!.order; q[j]!.order = t; redate(s); });
  },
  doNext(id: string) { store.set((s) => { const p = findPage(s, id); const min = Math.min(...s.pages.map((x) => x.order)); p.order = min - 1; p.due = today(); redate(s); p.due = today(); pageLog(p, "Moved to next"); }); },
  // Manual control.
  /** Start keyword ideas again (live: the plan job starts on the next tick). */
  findKeywordIdeas() { store.set((s) => { s.planError = undefined; s.discovery = "running"; s.discoveryStep = 0; s.discoveryAt = now(); }); },
  setMode(mode: "manual" | "auto") { store.set((s) => { s.mode = mode; s.toast = { at: now(), text: mode === "manual" ? "Manual: nothing starts until you press Start" : "Autopilot: pages start at your pace" }; }); },
  setCheck(k: "outline", v: boolean) { store.set((s) => { s.checks = { ...(s.checks ?? {}), [k]: v }; }); },
  startPage(id: string) { store.set((s) => { const p = findPage(s, id); if (p.state === "paused") p.state = "queued"; const retry = !!p.startError; p.go = true; p.startError = undefined; pageLog(p, retry ? "You tried again" : "You started it"); }); },
  startOn(id: string, day: string) { store.set((s) => { const p = findPage(s, id); p.startOn = day || undefined; if (day) p.due = day; pageLog(p, day ? `Set to start on ${day}` : "Start day cleared"); }); },
  backToIdeas(id: string) {
    store.set((s) => { const p = findPage(s, id); if (!["queued", "paused", "proposed"].includes(p.state)) return; p.state = "stopped"; pageLog(p, "Moved back to ideas");
      if (!s.candidates.some((c) => c.keyword === p.keyword)) { const c = scoreOwnKeyword(p.keyword); Object.assign(c, { section: "new", ticked: false, volume: p.volume, kd: p.kd, tp: p.tp, ranks: p.ranks, topic: p.topic }); s.candidates.unshift(c); } });
  },
  /** Your own idea, straight into the plan (or into Ideas). Returns the page id when planned. */
  addOwn(keyword: string, opts: { plan: boolean; startOn?: string; selfWrite?: boolean }) {
    const k = keyword.trim().toLowerCase(); if (!k) return undefined;
    store.set((s) => { if (!s.candidates.some((c) => c.keyword === k)) { const c = scoreOwnKeyword(k); c.section = "new"; c.why = "Added by you"; s.candidates.unshift(c); } });
    if (!opts.plan) return undefined;
    const c = store.get().candidates.find((x) => x.keyword === k); if (!c) return undefined;
    const id = planActions.planKeywords([c.id])[0];
    if (id) store.set((s) => { const p = findPage(s, id); p.log.push({ at: stamp(), text: "Added by you" }); if (opts.startOn) { p.startOn = opts.startOn; p.due = opts.startOn; } if (opts.selfWrite) p.selfWrite = true; });
    return id;
  },
  /** Add the rows picked from an uploaded plan. Pillars go first so their posts can link to them; a row
   *  with a page link improves that page; dates from the plan are kept; types the writer doesn't make are kept on the
   *  calendar for the team. Returns how many were added. */
  importPlan(rows: ImportRow[], also = 0): number {
    const site = store.get().context?.site ?? "";
    const sorted = [...rows.filter((r) => r.type === "pillar"), ...rows.filter((r) => r.type !== "pillar")];
    let n = 0;
    for (const r of sorted) {
      const k = r.keyword.trim().toLowerCase(); if (!k) continue;
      if (store.get().pages.some((p) => p.keyword === k && p.state !== "stopped")) continue;
      const id = planActions.addOwn(k, { plan: true, selfWrite: NOT_WRITTEN.has(r.type) }); if (!id) continue;
      const all = store.get();
      store.set((s) => {
        const p = findPage(s, id); const path = ownPath(r.url, site);
        if (r.title) p.planTitle = r.title;
        p.kind = TYPE_KIND[r.type]; p.template = TYPE_LABEL[r.type]; p.contentType = TYPE_LABEL[r.type];
        const notes = notesFor(r); if (notes) p.instructions = notes;
        if (path) { p.action = "improve"; p.url = path; }
        if (r.date) { p.due = r.date; p.dueFixed = true; }
        const need = checkRow(r, all, rows).needs; if (need.length) p.needs = need;
        p.why = `From your plan${r.source ? ` · ${r.source}` : ""}`;
        p.log = [{ at: stamp(), text: `From your uploaded plan${r.source ? ` (${r.source})` : ""} · ${TYPE_LABEL[r.type]}` }];
      });
      n++;
    }
    // `also`: posts and newsletter items sent to their agents from the same upload, counted in the one message.
    if (n || also) store.set((s) => { if (n) redate(s); s.toast = { at: now(), href: n ? "/board" : "/social/posts", text: `Added ${n + also} from your plan` }; });
    return n;
  },
  /** A white paper made into a download: where its PDF and sign-up page are. */
  setDownload(id: string, d: { pdf: string; page: string }) { store.set((s) => { const p = findPage(s, id); p.download = d; pageLog(p, "Made into a download: a PDF and a sign-up page"); }); },
  /** Notes for the writer on one page (customer notes for a case study, sources for a white paper). */
  addPageNotes(id: string, text: string) { const t = text.trim(); if (!t) return; store.set((s) => { const p = findPage(s, id); p.instructions = [p.instructions, `From you: ${t}`].filter(Boolean).join("\n\n"); pageLog(p, "Notes added for the writer"); }); },
  /** An uploaded item's needs: one marked done; a case study's customer yes (publishing waits for it). */
  doneNeed(id: string, need: string) { store.set((s) => { const p = findPage(s, id); p.needs = (p.needs ?? []).filter((x) => x !== need); if (/customer's yes/i.test(need)) p.customerOk = true; pageLog(p, `Done: ${need}`); }); },
  /** `by`: who approved, when it's someone other than the asker (the asker gets a note). */
  approveBrief(id: string, by?: string) {
    store.set((s) => {
      const p = findPage(s, id); if (needsMeaning(p)) return;
      p.briefOk = true; if (p.state === "researching" && p.research && p.outline) { p.state = s.connections.claude ? "writing" : "waiting_claude"; p.t = now(); }
      settleAsk(s, p, "outline", by); pageLog(p, by ? `Outline approved by ${by}` : "Outline approved");
    });
  },
  pausePage(id: string) { store.set((s) => { const p = findPage(s, id); p.state = p.state === "paused" ? "queued" : "paused"; pageLog(p, p.state === "paused" ? "Paused" : "Resumed"); }); },
  removePage(id: string) { store.set((s) => { const p = findPage(s, id); p.state = "stopped"; pageLog(p, "Removed (kept 90 days)"); }); },
  bringBackPage(id: string) { store.set((s) => { const p = findPage(s, id); p.state = "queued"; pageLog(p, "Brought back"); redate(s); }); },
  editQueuedKeyword(id: string, keyword: string) {
    store.set((s) => { const p = findPage(s, id); if (!keyword.trim()) return; p.related = [p.keyword, ...p.related.filter((r) => r !== keyword)]; p.keyword = keyword.trim(); p.research = undefined; p.outline = undefined; pageLog(p, `Main keyword changed to “${keyword.trim()}”`); });
  },
  mergePages(id: string, intoId: string) {
    store.set((s) => { const a = findPage(s, id); const b = findPage(s, intoId); b.related = [...b.related, a.keyword, ...a.related]; a.state = "stopped"; pageLog(a, `Merged into “${b.keyword}”`); pageLog(b, `“${a.keyword}” merged in`); });
  },
  approveProposed(id: string) { store.set((s) => { const p = findPage(s, id); p.state = "queued"; p.order = Math.max(...s.pages.map((x) => x.order)) + 1; redate(s); pageLog(p, "Approved from Proposed"); }); },
  rejectProposed(id: string) { store.set((s) => { const p = findPage(s, id); p.state = "stopped"; p.notForReason = "Not for us"; pageLog(p, "Not for us"); }); },
  pauseAll(on: boolean) { store.set((s) => { s.paused = on; }); },
  removeRule(r: string) { store.set((s) => { s.rules = s.rules.filter((x) => x !== r); }); },
};
