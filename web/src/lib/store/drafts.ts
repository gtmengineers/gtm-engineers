// The demo writer's stand-ins on the page draft: open a live page, follow the outline, re-check sources, add a customer
// example, act on a note. Live drafts are written by the customer's own AI (live-jobs.ts).
import { demoDraft, demoOutline, demoResearch } from "../demo-lazy";
import { PLACEHOLDER, pageKind } from "../search-kit";
import { uid } from "../uid";
import type { Block, Page, State } from "../types";
import { now, stamp, today } from "./state";
import { current, pageLog } from "./page-kit";
import { demoSources } from "../search-sources";

/** The draft follows the outline the person shaped: their order, their headings, removed sections left out, added ones written. */
const ADDED_BODY: Record<string, string> = {
  "Common mistakes": "Letting approvals happen over email, and keeping signed copies in personal folders.",
  "Tools that help": "A shared calendar works for a handful of contracts; contract software takes over once several people share them.",
  "Why it matters": "Missed dates cost money, and nobody is sure who decided.",
};
/** The page as it is live today, loaded into the editor (version 1), researched, so the score and guidelines show at once. */
function openLivePage(s: State, p: Page, sp: NonNullable<State["audit"]>["pages"][number]) {
  const kind = pageKind(p.keyword, p.action, p.url);
  p.research = demoResearch(p.keyword, p.ranks, s.context?.site, kind === "feature" ? "renewal" : kind);
  p.sources = demoSources(p.keyword, p.research.serp.length);
  p.outline = demoOutline(p.keyword, [], kind);
  const raw = demoDraft(p.keyword, sp.title, [], kind).blocks.filter((b) => !b.text.startsWith("Related: "));
  // Keep sections until the live page's word count: it's shorter than the top pages, which is why it's here.
  const live: Block[] = []; let words = 0;
  for (const b of raw) { const n = b.text.split(/\s+/).length; if (live.length > 2 && b.kind === "h2" && words + n > sp.words) break; live.push({ ...b, id: uid() }); words += n; }
  // The page's real title, never its address (QA grades 8: the H1 read "/blog/saas-contracts").
  live[0] = { id: uid(), kind: "h1", text: sp.title && !/^\/[\w/-]*$/.test(sp.title.trim()) ? sp.title : p.outline.title };
  p.versions = [{ v: 1, at: stamp(), blocks: live, by: "you" }]; p.flags = []; p.state = "review"; p.round = 1; p.t = now(); p.startedOn = today();
  pageLog(p, `Opened ${sp.url} as it is live (Content Score ${sp.score}) to optimize`);
}

function followOutline(blocks: Block[], o: NonNullable<Page["outline"]>): Block[] {
  const first = blocks.findIndex((b) => b.kind === "h2");
  const head = first < 0 ? blocks : blocks.slice(0, first);
  const segs: Block[][] = [];
  blocks.slice(first < 0 ? blocks.length : first).forEach((b) => { if (b.kind === "h2") segs.push([b]); else segs[segs.length - 1]?.push(b); });
  const out = [...head];
  for (const sec of o.sections) {
    if (sec.block === ("skip" as string)) continue;
    const seg = segs.find((g) => g[0]!.text === (sec.orig ?? sec.h));
    if (seg) { if (seg[0]!.text !== sec.h) seg[0] = { ...seg[0]!, text: sec.h }; out.push(...seg); }
    else out.push({ id: uid(), kind: "h2", text: sec.h }, { id: uid(), kind: "p", text: ADDED_BODY[sec.h] ?? `${sec.question} In short, for a small team: keep every contract in one place and decide who signs off.` });
  }
  return out;
}

/** Run the source check again on a rewritten block: any number that isn't in the person's examples is flagged. */
function recheck(s: State, p: Page, blockId: string) {
  const b = current(p).blocks.find((x) => x.id === blockId); if (!b) return;
  const nums = b.text.match(/\b\d+(?:[.,]\d+)?\b/g) ?? [];
  const sourced = (n: string) => s.proof.some((x) => x.fact.includes(n)) || s.context?.productFacts.some((x) => x.includes(n));
  const bad = nums.filter((n) => !sourced(n) && !["30", "60", "90", "10"].includes(n));
  if (bad.length) p.flags.push({ id: uid(), level: "red", blockId, kind: "No source", text: `The rewrite says “${bad[0]}” without a source.`, fix: b.text.replace(new RegExp(`[^.]*\\b${bad[0]}\\b[^.]*\\.\\s*`), ""), state: "open" });
}

/** Put a real customer result into the draft, word for word, as its own paragraph with its own source.
 *  Fills the placeholder if there is one, never duplicates; saved to the library only when the person said so. */
function addExample(s: State, p: Page, bl: Block[], fact: string, blockId: string | undefined, save: boolean, source = "Added by you while reviewing"): string {
  if (save && !s.proof.some((x) => x.fact.trim() === fact.trim())) {
    const id = uid(); s.proofSources.push({ id, kind: "text", label: `Added while reviewing “${p.keyword}”`, status: "read" });
    s.proof.push({ id: uid(), sourceId: id, fact, type: "case study", date: today().slice(0, 7), topics: [p.keyword] });
  }
  if (bl.some((b) => b.text.includes(fact.replace(/\.$/, "")))) return "That result is already in the page (in the customer results section), so I didn't add it twice.";
  const ph = bl.find((b) => b.text === PLACEHOLDER);
  const h = bl.findIndex((b) => b.kind === "h2" && /^What (?!is)|in practice/.test(b.text));
  if (ph) { ph.text = fact; ph.changed = true; ph.source = source; }
  else {
    const nb: Block = { id: uid(), kind: "p", text: fact, changed: true, source };
    if (h >= 0) {
      let end = h + 1; while (end < bl.length && bl[end]!.kind !== "h2") end++;
      while (end > h + 1 && bl[end - 1]!.text.startsWith("Related: ")) end--;
      bl.splice(end, 0, nb);
      if (/^What (?!is)/.test(bl[h]!.text)) { bl[h]!.text = "What customers saw"; bl[h]!.changed = true; }
    } else { const i = bl.findIndex((b) => b.id === blockId); bl.splice(i >= 0 ? i + 1 : bl.length, 0, nb); }
  }
  p.flags.forEach((f) => { if (f.kind === "Customer result needed" && f.state === "open") f.state = "fixed"; });
  return `Added it word for word as its own paragraph in the customer results section${ph ? " (it replaced the placeholder)" : ""}.${save ? " Saved to your examples too." : " Not saved to your examples; add it in Settings → Examples to reuse it."}`;
}

/** One sentence, shorter: drop its last clause (after a comma, "and", "so" or a dash) if 6+ words are left. */
function trimClause(t: string): string {
  const m = /^(.*?)(?:,| —| -| and | so | which | because )[^,]*?([.!?])$/.exec(t.trim());
  const cut = m && m[1]!.split(/\s+/).length >= 6 ? `${m[1]!.replace(/[,;:]$/, "")}${m[2]}` : t;
  return cut.length < t.length ? cut : t;
}

/** Demo stand-in for their Claude acting on a note: use the proof it names, cut or tone down when asked. */
function rewriteFor(text: string, note: string, status: string, proof: State["proof"]): string {
  const n = note.toLowerCase();
  const sentences = text.split(/(?<=\.)\s+/);
  // Shorter, a worked example, or both (each part of the note is done, not just the first one it matches).
  const short = status === "differently" || /shorter|shorten|tighter|trim|\bcut\b/.test(n);
  const worked = /\bexample|worked|for instance|\d+\s*\/\s*\d+/.test(n) && !/\b(customer|client|case stud|testimonial|proof)/.test(n);
  if (short || worked) {
    // Shorter means shorter: two sentences become one; one sentence loses its last clause; a line that
    // can't lose anything stays as it is (and the reply says so).
    const kept = !short ? text : sentences.length > 1 ? sentences.slice(0, Math.max(1, Math.floor(sentences.length * 0.67))).join(" ") : trimClause(text);
    const days = n.match(/(\d+)\s*\/\s*(\d+)(?:\s*\/\s*(\d+))?/);
    const ex = days ? `For example: reminders ${days[1]}, ${days[2]}${days[3] ? ` and ${days[3]}` : ""} days before the notice date, each to the contract's owner.` : "For example: one owner per contract, with a reminder well before the notice period.";
    return worked ? `${kept} ${ex}` : kept;
  }
  const named = proof.find((p) => note.split(/\W+/).some((w) => w.length > 3 && /^[A-Z]/.test(w) && p.fact.includes(w)));
  if (named) return `${sentences.slice(0, 2).join(" ")} ${named.fact}`;
  if (/salesy|pushy|less sell/.test(n)) return sentences.filter((x) => !/fernway/i.test(x)).join(" ") || text;
  if (/generic|vague|example|specific/.test(n)) return proof[0] ? `${sentences[0]} For example: ${proof[0].fact}` : `${sentences[0]} In practice, that means one owner per contract and a reminder well before the notice period.`;
  if (/simpl|plain|jargon/.test(n)) return sentences.map((x) => x.replace(/\b(utili[sz]e|leverage)\b/gi, "use")).join(" ");
  return `Put simply: ${text.charAt(0).toLowerCase()}${text.slice(1)}`;
}
export { openLivePage, followOutline, recheck, addExample, rewriteFor };
