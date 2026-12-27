// Small helpers every action and the engine share: notifications, page log, versions, dates.
import { demoUsed, seedBrain } from "../brain";
import { nameOf } from "../competitors";
import { isLive } from "../mode";
import { uid } from "../uid";
import type { Block, Candidate, Page, Repurpose, RepurposeKind, State } from "../types";
import { addDays, now, stamp, store, thursday, today } from "./state";
import { publicFolder, DEFAULT_ARTICLE_FOLDER } from "../article";
import { slugFor } from "../markdown";

const notify = (s: State, text: string, href: string) => { s.notifs.unshift({ id: uid(), at: stamp(), text, href, read: false }); };
const pageLog = (p: Page, text: string) => p.log.unshift({ at: stamp(), text });
const findPage = (s: State, id: string) => s.pages.find((p) => p.id === id)!;
/** Inside a store.set: the facts this draft leans on (see act.brainUsed). Undefined in live (not recorded here). */
function usedIn(s: State, agent: import("../brain").BrainAgent, tone?: string): string[] | undefined {
  if (isLive()) return undefined;
  if (!s.brain && s.context) s.brain = seedBrain(s.context, tone, s.competitors.filter((c) => c.on).map((c) => nameOf(c.domain)));
  return s.brain ? demoUsed(agent, s.brain) : [];
}

// ---- Repurpose: an approved page becomes a LinkedIn post, a LinkedIn carousel, an Instagram carousel and an X thread.
// The customer's Claude writes them; these are the demo stand-ins, built from the page's own headings and facts.
// : a post turns into the formats the
// other agents publish (LinkedIn post and carousel, a 9:16 presenter video, a newsletter section, an ad set, an X thread);
// each is built from the post's own headings and lines, previewed as it will look and handed to its agent.
export const REPURPOSE_LABEL: Record<RepurposeKind, string> = { "li-post": "LinkedIn post", "li-carousel": "LinkedIn carousel", video: "Short video", newsletter: "Newsletter section", ads: "Ad set", "x-thread": "X thread", "ig-carousel": "Instagram carousel" };
/** Offered, in this order; the first four are picked to start. Instagram stays readable on older pages only (B2B). */
export const REPURPOSE_KINDS: RepurposeKind[] = ["li-post", "li-carousel", "video", "newsletter", "ads", "x-thread"];
export const REPURPOSE_START: RepurposeKind[] = ["li-post", "li-carousel", "video", "newsletter"];
/** Where a page lives (or will) on the customer's site, one rule for publishing, the approve dialog and repurposed
 *  posts: a rewrite keeps its address; a published page uses the address it went out at; otherwise the publishing
 *  folder (blog by default) and the keyword's slug. */
export function pagePath(p: Pick<Page, "action" | "url" | "publish" | "keyword" | "slug">, conn: State["connections"] = store.get().connections): string {
  if (p.action === "improve" && p.url) return p.url;
  const live = p.publish?.liveUrl?.replace(/^https?:\/\/[^/]+/, "");
  if (live) return live;
  const pub = conn.publish;
  return `${publicFolder(pub?.folder || (pub?.detected?.kind === "github" ? pub.detected.folder : "")) || publicFolder(DEFAULT_ARTICLE_FOLDER)}${slugFor(p.slug || p.keyword)}/`;
}
function pagePoints(p: Page, site?: string) {
  const v = p.versions.at(-1); const title = p.outline?.title ?? p.keyword;
  const heads = (v?.blocks ?? []).filter((b) => b.kind === "h2" && !/^faq|frequently/i.test(b.text)).map((b) => b.text).slice(0, 5);
  const paras = (v?.blocks ?? []).filter((b) => b.kind === "p" && b.text.length > 40 && !b.text.startsWith("Related")).map((b) => b.text.split(/(?<=\.)\s/)[0]!).slice(0, 6);
  const url = `${site ?? "your site"}${pagePath(p)}`;
  return { title, heads, paras, url, pts: (heads.length ? heads : paras).slice(0, 4) };
}
function repurposeOne(p: Page, kind: RepurposeKind, site?: string, delay = 0): Repurpose {
  // Live: the customer's AI writes it with the format's skill (components/content-page/repurpose.tsx starts it).
  if (isLive() && kind !== "ads") return { kind, readyAt: now(), state: "draft", text: "", writing: true };
  const { title, paras, url, pts } = pagePoints(p, site); const at = now() + delay;
  const text = kind === "li-post" ? `${paras[0] ?? title}\n\nWhat we cover:\n${pts.map((x) => `→ ${x}`).join("\n")}\n\nThe full guide is in the first comment.`
    : kind === "li-carousel" || kind === "ig-carousel" ? [`Slide 1: ${title}`, ...pts.map((x, i) => `Slide ${i + 2}: ${x}`), `Slide ${pts.length + 2}: Read the guide at ${url}`].join("\n")
    : kind === "video" ? [...(paras.length ? paras.slice(0, 4) : [title, ...pts.slice(0, 3)]).map((x) => (/[.?!]$/.test(x) ? x : `${x}.`)), `The full guide is on ${site ?? "our site"}.`].join("\n")
    : kind === "newsletter" ? [title, paras[0] ?? "", paras[1] ?? "", `Read the guide: ${url}`].filter(Boolean).join("\n")
    : kind === "ads" ? [title.split(/[:|]/)[0]!.trim(), ...pts.slice(0, 3)].join("\n")
    : [`1/ ${paras[0] ?? title}`, ...pts.map((x, i) => `${i + 2}/ ${x}`), `${pts.length + 2}/ Full guide: ${url}`].join("\n\n");
  return { kind, readyAt: at, state: "draft", text };
}
function repurposeDrafts(p: Page, site?: string, kinds: RepurposeKind[] = REPURPOSE_START): Repurpose[] {
  return kinds.map((k, i) => repurposeOne(p, k, site, 1500 + i * 1200));
}
const openRed = (p: Page) => p.flags.filter((f) => f.level === "red" && f.state === "open").length;
const openAmber = (p: Page) => p.flags.filter((f) => f.level === "amber" && f.state === "open").length;
const current = (p: Page) => p.versions[p.versions.length - 1]!;
const newVersion = (p: Page, by: "claude" | "you", edit: (blocks: Block[]) => void) => {
  const blocks = structuredClone(current(p).blocks).map((b) => ({ ...b, changed: false }));
  edit(blocks);
  const before = current(p).blocks;
  const same = blocks.length === before.length && blocks.every((b, i) => b.text === before[i]!.text);
  if (!same) p.versions.push({ v: p.versions.length + 1, at: stamp(), blocks, by });
};
// Dates follow the pace: weekly and slower start on Thursdays; faster paces spread through the week (weekdays skip Sat/Sun).
const dueFor = (s: State, i: number) => {
  if (s.cadence <= 4) return addDays(thursday(today()), Math.round(i * (28 / Math.max(1, s.cadence)) / 7) * 7);
  if (s.cadence === 21) { let d = today(); let n = 0; while (true) { d = addDays(d, 1); const wd = new Date(d).getDay(); if (wd !== 0 && wd !== 6) { if (n === i) return d; n++; } } }
  return addDays(today(), 1 + Math.round(i * (28 / s.cadence)));
};
const redate = (s: State) => {
  s.pages.filter((p) => p.state === "queued").sort((a, b) => a.order - b.order)
    // Slots count from today: pages in progress take the first ones; published pages are done and take none (QA2: the
    // next planned page landed a month out because every page ever published still held a slot).
    .forEach((p, i) => { if (p.dueFixed) return; const inProgress = s.pages.filter((x) => !["queued", "proposed", "stopped", "published"].includes(x.state)).length; p.due = dueFor(s, inProgress + i); });
};
const toPage = (c: Candidate, order: number, due: string, state: Page["state"] = "queued"): Page => ({
  ...c, state, order, due, versions: [], flags: [], notes: [], round: 0, proofIds: [], askProof: "no", log: [{ at: stamp(), text: state === "proposed" ? "Proposed" : "Approved at keyword review" }],
});
/** A step a teammate was asked to approve is done: the ask clears, and when the teammate approved it the
 *  asker gets a note in the app. */
const settleAsk = (s: State, p: Page, what: "outline" | "draft", by?: string) => {
  const a = p.ask; if (!a || a.what !== what) return;
  delete p.ask;
  if (by && by.toLowerCase() !== (a.by ?? "").toLowerCase()) notify(s, `${by} approved the ${what} for “${p.keyword}”`, `/content/${p.id}`);
};

export { settleAsk, notify, pageLog, findPage, usedIn, repurposeDrafts, repurposeOne, openRed, openAmber, current, newVersion, dueFor, redate, toPage };
