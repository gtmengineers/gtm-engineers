// Where a searcher is (a customer): ready to buy, comparing options, or learning. Shared by the keyword plan
// (pipeline/search/keywords.ts, where the judge's answer wins) and the screens (ideas saved before stages existed).
import type { Stage } from "./types";

export type SellerKind = "services" | "software";
/** Dotted acronyms as one word ("n.o.c" → "noc"). */
export const undot = (k: string) => k.replace(/\b(?:[a-z]\.){2,}[a-z]?\.?/g, (m) => m.replace(/\./g, ""));
/** A services firm (managed SOC, VAPT, consulting) or a software seller, from its own pitch and offerings. */
export function sellerKind(pitch: string, offerings: string[]): SellerKind {
  return /\bservices?\b|\bmanaged\b|consult|agency|outsourc|as a service|\bassessments?\b|penetration testing|\baudit/i.test(`${pitch} ${offerings.join(" ")}`) ? "services" : "software";
}
export const LEARN = /^(what|why|how|when|who|which|is|are|does|do)\b|\bmeaning\b|\bmeans\b|\bdefin|\bstands? for\b|\bexplained\b|\bexamples?\b|\btutorial\b|\bwiki\b|\bguide\b/;
const COMPARE = /\b(best|top|vs|versus|alternatives?|compare|comparison|reviews?|rated|ranking)\b/;
const BUY: Record<SellerKind, RegExp> = {
  services: /\b(services?|providers?|compan(y|ies)|firms?|agenc(y|ies)|consult\w*|outsourc\w*|as a service|managed|pricing|prices?|costs?|quotes?|hire|vendors?|near me|solutions?|partners?)\b/,
  software: /\b(software|tools?|platforms?|apps?|solutions?|pricing|prices?|costs?|vendors?|systems?|demo|free trial)\b/,
};
/** Ready to buy, comparing, or learning, from the words and the keyword data's own intent; the judge's answer wins. */
export function stageOf(keyword: string, intents: string[], kind: SellerKind): Stage {
  const k = undot(keyword);
  if (LEARN.test(k)) return "learn";
  if (COMPARE.test(k)) return "compare";
  if (BUY[kind].test(k)) return "buy";
  if (intents.some((i) => /transactional/.test(i))) return "buy";
  if (intents.some((i) => /commercial/.test(i))) return "compare";
  return "learn";
}
export const STAGE_RANK: Record<Stage, number> = { buy: 3, compare: 2, learn: 1 };
