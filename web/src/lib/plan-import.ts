// Uploaded content plans on the screen: what each type is called, where it goes, the writing rules it adds,
// and what it still needs. The reading is on the server (pipeline/search/plan-import.ts).
import type { ImportRow, ImportType } from "@/pipeline/search/plan-import";
import type { State } from "./types";

export type { ImportRow, ImportType };
export const TYPE_LABEL: Record<ImportType, string> = {
  blog: "Blog post", comparison: "Compare page", feature: "Feature page", case_study: "Case study", white_paper: "White paper",
  pillar: "Pillar page", social: "LinkedIn post", newsletter: "Newsletter", team: "Your team",
};
/** Where each type goes once added. */
export const TYPE_GOES: Record<ImportType, string> = {
  blog: "Written by your AI", comparison: "Written by your AI", feature: "Written by your AI", case_study: "Written by your AI from your notes",
  white_paper: "Written by your AI", pillar: "Written by your AI, before its posts", social: "To Social › Posts, written by your AI", newsletter: "To Newsletter, in your next issue",
  team: "On the calendar for your team",
};
/** The name the writer sees ("Plan a case study page…"). */
export const TYPE_KIND: Record<ImportType, string> = {
  blog: "blog post", comparison: "comparison", feature: "feature", case_study: "case study", white_paper: "white paper (long-form, downloadable)",
  pillar: "pillar (the hub its posts link to)", social: "LinkedIn post", newsletter: "newsletter", team: "team",
};
/** Types the Search writer doesn't make: kept on the calendar, written by the team (or the Social/Newsletter agents). */
export const NOT_WRITTEN = new Set<ImportType>(["social", "newsletter", "team"]);

// The rules each type adds to the writer's notes (they ride with "The company's notes for this page").
const RULES: Record<ImportType, string> = {
  blog: "",
  comparison: "A comparison page. Be fair: say where each option is the better pick. Every fact about a competitor (price, plan, feature) must come from the research or their own site, with the month you saw it; never guess. A table comparing the options side by side, then who each one suits.",
  feature: "A feature or product page for buyers: the problem, what it does, how it works, proof, one clear next step. Only claims about the product that are in the company's facts or proof; never invent a feature, number or integration.",
  case_study: "A customer case study: the customer, their problem before, what they did, the results, a quote. Use only the facts, numbers and quotes in the notes below and the proof. Never invent a number, result or quote: where one is missing, leave a [Needs: …] placeholder.",
  white_paper: "A white paper or report, long-form: an executive summary, the problem with evidence, the approach, practical steps, a conclusion. Every claim and number has a source (the research, the proof or the notes). It will be offered as a download.",
  pillar: "A pillar page: the complete overview of the topic, one section per subtopic, each section short with a link to its own post. Written before the posts under it.",
  social: "", newsletter: "", team: "",
};

/** The writer's notes for an uploaded row: the type's rules, then the plan's own title, outline and notes. */
export function notesFor(r: ImportRow): string {
  return [
    RULES[r.type],
    r.title && r.title.toLowerCase() !== r.keyword ? `The plan's title: ${r.title}` : "",
    r.outline.length ? `Use this outline from the company's plan (keep its sections and order):\n${r.outline.map((h) => `- ${h}`).join("\n")}` : "",
    r.notes ? `From the company's plan: ${r.notes}` : "",
  ].filter(Boolean).join("\n\n");
}

const norm = (u: string) => u.toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/[?#].*$/, "").replace(/\/+$/, "");
/** The path of a page on the company's own site, or null when the link is to another site. */
export function ownPath(url: string, site: string): string | null {
  if (!url.trim()) return null;
  const u = norm(url), s = norm(site);
  if (url.trim().startsWith("/")) return url.trim().replace(/\/+$/, "") || "/";
  if (s && (u === s || u.startsWith(`${s}/`))) return u.slice(s.length) || "/";
  return null;
}

export type Check = { dup?: string; competes?: string; improves?: string; needs: string[] };
/** What the preview flags for a row: already in the plan, competes with one of your pages, improves an existing one,
 *  and what it needs before writing. */
export function checkRow(r: ImportRow, s: State, all: ImportRow[]): Check {
  const needs: string[] = [];
  const inPlan = s.pages.find((p) => p.keyword === r.keyword && p.state !== "stopped");
  const twice = all.filter((x) => x.keyword === r.keyword).length > 1;
  const path = ownPath(r.url, s.context?.site ?? "");
  const audit = s.audit?.pages ?? [];
  const words = (k: string) => new Set(k.split(/\s+/).filter((w) => w.length > 2));
  const close = (a: string, b: string) => { const A = words(a), B = words(b); if (!A.size || !B.size) return false; let n = 0; A.forEach((w) => { if (B.has(w)) n++; }); return n / Math.max(A.size, B.size) >= 0.75; };
  const comp = !path ? audit.find((p) => p.keyword && (p.keyword === r.keyword || close(p.keyword, r.keyword))) : undefined;
  if (r.keywordGuessed && !NOT_WRITTEN.has(r.type)) needs.push("Check the keyword (made from the title)");
  if (r.type === "case_study" && (r.notes.length < 80 && !r.outline.length)) needs.push("Customer notes or numbers");
  if (r.type === "case_study") needs.push("The customer's yes before publishing");
  if (r.type === "white_paper" && r.notes.length < 80) needs.push("Source material or your own data");
  if (r.type === "comparison") {
    const named = s.competitors.map((c) => c.domain.replace(/^www\./, "").split(".")[0]!.toLowerCase()).filter((n) => n.length > 2 && `${r.keyword} ${r.title}`.toLowerCase().includes(n));
    if (named.length) needs.push(`Your yes to name ${named.map((n) => n[0]!.toUpperCase() + n.slice(1)).join(", ")} (asked in review)`);
  }
  if (r.url && !path) needs.push("The page link is on another site");
  return {
    dup: inPlan ? "Already in your plan" : twice ? "Twice in this plan" : undefined,
    competes: comp ? `Competes with ${comp.url}` : undefined,
    improves: path ? `Improves ${path}` : undefined,
    needs,
  };
}
