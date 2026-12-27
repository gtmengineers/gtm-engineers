// Demo drafts saved by older builds, brought in line on load (QA grades 7–11). Pure, so it's checked on its own
// (components/agent-search/consistency.check.ts). New drafts are generated clean; this only repairs saved ones.
import type { Block, Flag, Page } from "./types";
import { keywordTitle } from "./keyword-title";

// Machine-sounding or unsupported copy the demo once seeded into drafts.
const STRIP: RegExp[] = [
  /In today's fast-paced business landscape, managing contracts seamlessly is crucial for teams of every size\.\s*/g,
  /\s*Moreover, a robust process doesn't just save time, but it also empowers your team to navigate every renewal with confidence\./g,
  /\s*On average, teams save 12 hours a week once they move contracts into one place\./g,
];
const DROP: RegExp[] = [/^\S+'s AI negotiates better (?:renewal )?terms for you automatically[.,].*$/, /^Teams save 12 hours a week once they do this\.$/];

const plural = (x: string) => { const last = x.trim().split(/\s+/).pop() ?? ""; return /[^s]s$/i.test(last) && !/(ness|is|us|ss)$/i.test(last); };

/** "What is contract renewal reminders?" → "What are …?" (a plural keyword takes "are"). */
export function whatIsAre(h: string): string {
  const m = /^What is (.+?)\?$/.exec(h); if (!m) return h;
  return plural(m[1]!) ? `What are ${m[1]}?` : h;
}

/** "SaaS contracts: what it is and how to use it" → "…: what they are and how to use them". */
export function titleAgree(t: string): string {
  const m = /^(.+?): what it is and how to use it$/.exec(t);
  return m && plural(m[1]!) ? `${m[1]}: what they are and how to use them` : t;
}

/** "SaaS contracts is how a team…" → "SaaS contracts are how a team…". */
function isHow(t: string): string {
  const m = /^([A-Z][\w -]{2,60}?) is how /.exec(t);
  return m && plural(m[1]!) ? t.replace(`${m[1]} is how `, `${m[1]} are how `) : t;
}

export function cleanDemoBlocks(blocks: Block[], title: string): { blocks: Block[]; dropped: Set<string> } {
  const dropped = new Set<string>(); const out: Block[] = [];
  for (const b0 of blocks) {
    let b = { ...b0 };
    if (DROP.some((r) => r.test(b.text.trim()))) { dropped.add(b.id); continue; }
    for (const r of STRIP) b.text = b.text.replace(r, "");
    // A URL as the title ("/blog/saas-contracts") → the page's real title.
    if (b.kind === "h1" && /^\/[\w/-]*$/.test(b.text.trim()) && title) b = { ...b, text: title };
    if (b.kind === "h1") b.text = titleAgree(b.text);
    if (b.kind === "p") b.text = isHow(b.text);
    if (b.kind === "h2") {
      // Two headings glued together ("What is X?Why Y"): the text under it answers the first, so keep that one.
      const parts = b.text.split(/(?<=\?)(?=[A-Z])/);
      b.text = whatIsAre(parts[0]!.trim());
    }
    out.push(b);
  }
  return { blocks: out, dropped };
}

/** One saved demo page, cleaned: banned copy out (its checks marked fixed by your AI), a real title, split and
 *  grammatical headings, and the live address on the workspace's own site. */
export function cleanDemoPage(p: Page, site: string): Page {
  p = cleanRepurpose(p);
  if (!p.versions?.length) return fixHost(p, site);
  const title = titleAgree(p.outline?.title ?? keywordTitle(p.keyword));
  let touched = false; const gone = new Set<string>();
  const versions = p.versions.map((v) => { const r = cleanDemoBlocks(v.blocks, title); r.dropped.forEach((x) => gone.add(x)); if (r.blocks.length !== v.blocks.length || r.blocks.some((b, i) => b.text !== v.blocks[i]?.text)) touched = true; return { ...v, blocks: r.blocks }; });
  const flags: Flag[] = p.flags.map((f) => (gone.has(f.blockId) && f.state === "open" ? { ...f, state: "fixed", auto: true } : f));
  const outline = p.outline ? { ...p.outline, title: titleAgree(p.outline.title), titles: p.outline.titles.map(titleAgree), sections: p.outline.sections.map((x) => ({ ...x, h: whatIsAre(x.h), question: x.question ? whatIsAre(x.question) : x.question })) } : p.outline;
  return fixHost(touched || gone.size ? { ...p, versions, flags, outline } : { ...p, outline }, site);
}

/** Repurposed drafts made from a glued heading carry it too: "…tracking?Why renewals slip…" → "…tracking?". */
const unglue = (t: string) => t.replace(/\?(?=[A-Z])[^\n?]*/g, "?");
function deepUnglue<T>(x: T): T {
  if (typeof x === "string") return unglue(x) as T;
  if (Array.isArray(x)) return x.map(deepUnglue) as T;
  if (x && typeof x === "object") return Object.fromEntries(Object.entries(x).map(([k, v]) => [k, deepUnglue(v)])) as T;
  return x;
}
function cleanRepurpose(p: Page): Page {
  if (!p.repurpose?.length) return p;
  const r = p.repurpose.map((x) => { let text = unglue(x.text); for (const re of STRIP) text = text.replace(re, ""); return { ...x, text, data: x.data ? deepUnglue(x.data) : x.data }; });
  return JSON.stringify(r) === JSON.stringify(p.repurpose) ? p : { ...p, repurpose: r };
}

function fixHost(p: Page, site: string): Page {
  if (!site || !p.publish) return p;
  const fix = (u?: string) => (u ? u.replace(/^(https?:\/\/)(?:www\.)?[^/]+/, `$1${site}`) : u);
  const pub = p.publish as NonNullable<Page["publish"]> & { liveUrl?: string; liveGuess?: string };
  if (!pub.liveUrl && !pub.liveGuess) return p;
  return { ...p, publish: { ...pub, liveUrl: fix(pub.liveUrl), liveGuess: fix(pub.liveGuess) } as Page["publish"] };
}

/** Pages whose draft is another page's (its title is a different page's title), so its repurposed pieces were about
 *  that other page too. Demo saves only; lib/store/engine.ts rewrites each one from its own keyword and title. */
export function borrowedDrafts(pages: Page[]): Set<string> {
  const norm = (t?: string) => (t ?? "").trim().toLowerCase();
  const byTitle = new Map(pages.filter((p) => p.outline?.title).map((p) => [norm(p.outline!.title), p.id] as const));
  const out = new Set<string>();
  for (const p of pages) {
    const own = norm(p.outline?.title); const h1 = norm(p.versions?.at(-1)?.blocks.find((b) => b.kind === "h1")?.text);
    if (!own || !h1 || h1 === own) continue;
    const other = byTitle.get(h1); if (other && other !== p.id) out.add(p.id);
  }
  return out;
}
