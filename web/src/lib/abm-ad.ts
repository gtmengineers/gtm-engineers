// 1:1 ads: one master design per stage or offer, and a finished ad per target company. The master's picture is made
// once per size from the brief, with no words in it (credits, or the customer's own fal or Higgsfield key). The words
// are laid on top as sharp text by our renderer, so the company's name is always spelled right and nothing is redrawn
// per company. Per company: {company} and {industry} filled by code; "their problem" written by the customer's own
// Claude from that company's research; their logo only when switched on (off by default).
import type { Stage } from "./abm-flow";

export type AdSizeKey = "wide" | "square";
export const AD_OUT: Record<AdSizeKey, { label: string; w: number; h: number; gen: "li-1.91" | "li-1x1" }> = {
  wide: { label: "1200 × 627 · feed", w: 1200, h: 627, gen: "li-1.91" },
  square: { label: "1080 × 1080 · square", w: 1080, h: 1080, gen: "li-1x1" },
};
export type AdLayout = "left" | "over" | "number" | "quote";
export const LAYOUT_LABEL: Record<AdLayout, string> = { left: "Picture right, words left", over: "Words over the picture", number: "Big number", quote: "Quote card" };
export type AdBrief = { goal: string; who: string; message: string; proof: string; cta: string; picture: string; layout: AdLayout; never: string; stage?: Stage };
export type AdSlots = { name: boolean; industry: boolean; problem: boolean; logo: boolean; problemInstruction: string };
export type AdText = { headline: string; line: string; button: string };
export type AdPicture = { state: "none" | "making" | "ready" | "failed"; key?: string; error?: string; at?: string };
export type AdMaster = {
  id: string; name: string; brief: AdBrief; slots: AdSlots; sizes: AdSizeKey[]; text: AdText;
  pictures: Partial<Record<AdSizeKey, AdPicture>>; pay: "credits" | "fal" | "higgsfield";
  createdAt: string; updatedAt: string;
};
export type AdVersion = {
  masterId: string; accountId: string; status: "writing" | "draft" | "approved" | "waiting" | "failed";
  values: AdText; why: Partial<Record<keyof AdText, string>>; flags: string[]; images: Partial<Record<AdSizeKey, string>>; at: string; error?: string;
};
export const HEADLINE_MAX = 70, LINE_MAX = 90, BUTTON_MAX = 20;

/** {company} and {industry} filled; null when one it needs is missing (so the master's own words are used). */
export function fill(t: string, a: { name: string; industry?: string }): string | null {
  let miss = false;
  const out = t.replace(/\{(company|industry)\}/g, (_, k: string) => { const v = k === "company" ? a.name : a.industry; if (!v) miss = true; return v ?? ""; });
  return miss ? null : out;
}
/** Checks on one company's words: length, blanks left, numbers not in its research, a competitor named. */
export function checkAd(v: AdText, facts: string, competitors: string[] = []): string[] {
  const out: string[] = [];
  if (v.headline.length > HEADLINE_MAX) out.push(`Headline too long (${v.headline.length}/${HEADLINE_MAX})`);
  if (v.line.length > LINE_MAX) out.push(`Line too long (${v.line.length}/${LINE_MAX})`);
  if (/\[[^\]]*\]|\{[a-z]+\}/.test(`${v.headline} ${v.line}`)) out.push("A blank is left");
  for (const n of v.line.match(/\d[\d,.]*%?/g) ?? []) if (!facts.includes(n.replace(/%$/, ""))) { out.push(`A number with no source (${n})`); break; }
  const named = competitors.find((c) => c && `${v.headline} ${v.line}`.toLowerCase().includes(c.toLowerCase().split(".")[0]!)); if (named) out.push("Names a competitor");
  return out;
}
