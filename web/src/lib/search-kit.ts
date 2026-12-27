// Search & AI helpers that are real logic, not demo data: live uses them too, so they stay out of lib/demo.ts,
// which only demo mode downloads (lib/demo-lazy.ts).
import { isLive } from "./mode";
import { scoreOwnKeywordDemo } from "./demo-lazy";
import { uid } from "./uid";
import type { Candidate, SitePage } from "./types";

/** Where a customer result goes when they haven't given us one: we never make one up. */
export const PLACEHOLDER = "[Add a customer result here: a real number or story from one of your customers.]";

// The three assistants asked every Monday.
export const ENGINES = ["ChatGPT", "Gemini", "AI Overview"];

/** What kind of page a keyword needs: the renewal how-to, a product page (improving the home page or a "software" search),
 *  a comparison, a step-by-step guide or an explainer. Each gets its own outline and draft. */
export type PageKind = "renewal" | "feature" | "product" | "comparison" | "guide" | "explainer";
export function pageKind(keyword: string, action?: string, url?: string): PageKind {
  if (action === "improve" && url?.startsWith("/features")) return "feature";
  if (/renewal/.test(keyword)) return "renewal";
  if ((action === "improve" && url === "/") || /software|tool|platform/.test(keyword) && !/ vs |alternative|what is/.test(keyword)) return "product";
  if (/ vs |alternative/.test(keyword)) return "comparison";
  if (/^how |workflow|process|store|best practices/.test(keyword)) return "guide";
  return "explainer";
}
/** An existing product or feature page stays one when we improve it: same address, same selling job. */
export const isProductPage = (action?: string, url?: string) => action === "improve" && (url === "/" || !!url?.startsWith("/features"));

/** Pages most likely to gain the most visits soonest (ranking 4–20, below the top pages' score), biggest first. */
export function auditGain(p: SitePage): number { if (!p.position || p.position < 4 || p.position > 30 || p.score >= p.topAvg) return 0; return Math.round(p.volume * (p.position <= 10 ? 0.12 : 0.06) * ((p.topAvg - p.score) / 40)); }

/** Relative difficulty: KD adjusted for this site, easier where it already has pages on the topic. */
export function yourKd(kd: number, pagesOnTopic: number, you?: number | null): number {
  const k = kd * (pagesOnTopic ? 0.75 : 0.95) - (you && you <= 30 ? 6 : 0);
  return Math.max(1, Math.min(100, Math.round(k)));
}

/** A keyword the person adds. Live: nothing is made up; volume and difficulty stay 0 ("not measured") until research
 * measures them. The demo scores it from Fernway's made-up ranks.
 */
export function scoreOwnKeyword(keyword: string): Candidate {
  const k = keyword.trim().toLowerCase();
  if (isLive()) return { id: uid(), keyword: k, related: [], volume: 0, tp: 0, kd: 0, bp: 1, bpWhy: "You added this", contentType: /vs|alternative/.test(k) ? "Comparison" : /how/.test(k) ? "How-to guide" : "Explainer",
    level: 3, action: "new", aiOverview: false, why: "You added this.", section: "new", ticked: true, mine: true, ranks: {}, gap: "missing" };
  return scoreOwnKeywordDemo(k);
}
