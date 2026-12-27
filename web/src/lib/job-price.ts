// One price per job: a chip, a flow row, a panel's button and a step all show the same figure for the
// same job. The source is the price list (crates/engine/src/prices.json, served with each company's usual cost as
// /api/credits/me `prices`, in cents). Jobs listed here read it; a job not listed keeps the price its agent gives it.
// Prices before a job run never show sub-cent digits: "under 1¢" (audit minor 3). Receipts of what a run cost do.
import LIST from "../../../crates/engine/src/prices.json";
import { peekCredits } from "./credits-store";
import { money } from "./money";
import { t } from "./i18n";
import { isLive } from "./mode";

/** The price list's estimate in dollars, per unit (what /api/credits/me falls back to before any real runs). */
const LIST_USD = new Map((LIST as [string, string, string, number, string, number][]).map((r) => [r[0], Number(r[5]) || Number(r[3]) * 0.01]));

/** A job (flow id) → the price-list action it pays for, how many, and the unit said after the price. */
const JOBS: Record<string, { action: string; units?: number; per?: string }> = {
  "search.article": { action: "search.brief" },
  "search.refresh": { action: "search.brief" },
  "search.grow": { action: "search.brief" },
  "search.keywords": { action: "search.plan" },
  "search.competitors": { action: "search.competitor_research", per: "a site" },
  "linkedin.infographic": { action: "social.infographic_image" },
  "creatives.infographic": { action: "social.infographic_image" },
  // A carousel is 8–12 slides, one picture each: priced at the middle.
  "linkedin.carousel": { action: "social.infographic_image", units: 10 },
  "creatives.carousel": { action: "social.infographic_image", units: 10 },
  "linkedin.trending": { action: "social.viral_search", per: "a topic" },
  "newsletter.plan": { action: "newsletter.research" },
  "newsletter.another": { action: "newsletter.research" },
  "creatives.ads": { action: "creatives.ad_image", per: "a picture" },
  "pr.ideas": { action: "pr.angle_scan", per: "a day" },
  "pr.journalists": { action: "pr.find_journalists" },
  "pr.podcasts": { action: "pr.find_podcasts" },
  "pr.lists": { action: "pr.best_lists" },
  "pr.guest": { action: "pr.find_guest_posts" },
  "pr.write-guest": { action: "pr.guest_score" },
  "pr.reviews": { action: "pr.listings_check" },
  "pr.coverage": { action: "pr.coverage_scan" },
};

/** "$0.04", "$0.015", "$1.07", "under 1¢"; with a unit, "under 1¢ a topic". Nothing for free. */
export function priceText(usd: number, per?: string): string | undefined {
  if (!Number.isFinite(usd) || usd <= 0) return undefined;
  const s = usd < 0.01 ? t("under 1¢") : money(usd);
  return per ? `${s} ${per}` : s;
}

/** A price from the server in cents (credits/me), said the same way. */
export const centsPrice = (c: number, per?: string) => priceText(Number(c) * 0.01, per);

/** A price string an agent wrote ("$0.0015", "From $0.002 a row") with sub-cent figures said as "under 1¢". */
export function tidyPrice(p?: string): string | undefined {
  if (!p) return p;
  return p.replace(/\$0\.00\d*/g, "under 1¢").replace(/^From under 1¢/i, "Under 1¢").replace(/\bfrom under 1¢/g, "under 1¢");
}

/** The usual cost of one unit of an action, in dollars: this company's (credits/me), else the price list's. */
export function usualUsd(action: string): number | undefined {
  const c = peekCredits()?.prices?.[action];
  return c !== undefined ? Number(c) * 0.01 : LIST_USD.get(action);
}

/** Google Ads keyword plan: competitors' bids, plus Google's free ideas when connected (same sum as gads::plan::estimate_usd). */
export const keywordPlanUsd = (competitors: number, google: boolean) =>
  Math.round((competitors * 0.3 + (google ? 0 : (competitors + 1) * 0.09) + 0.17) * 100) / 100;
let adsPlan: number | undefined;
/** The keyword plan's estimate for this company's saved competitors (the panel's figure), once it has been read. */
export const setKeywordPlanEstimate = (usd: number) => { adsPlan = usd; };

/** The job's price, the same everywhere; undefined when the job isn't priced from the list (keep the agent's own). */
export function jobPrice(id: string): string | undefined {
  if (id === "ads.keywords") return adsPlan !== undefined ? priceText(adsPlan) : undefined;
  const j = JOBS[id];
  if (!j) return undefined;
  const one = usualUsd(j.action);
  return one === undefined ? undefined : priceText(one * (j.units ?? 1), j.per);
}

/** What the chip/row shows: the list price when there is one, else the agent's own price tidied. */
export const shownPrice = (id: string, own?: string) =>
  // A real company's keyword plan: no figure until its own estimate is read (never the demo's 3-competitor $0.90).
  id === "ads.keywords" && isLive() ? jobPrice(id) : jobPrice(id) ?? tidyPrice(own);
