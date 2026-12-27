// What Search research costs, in one place: the caps the server spends within (pipeline/search/serp.ts
// re-exports them) and the usual cost every button shows before it runs ("usually $0.04"), with the range and cap in
// its hover. Dollars at cost; never a supplier's name.
import { money } from "./money";

export const SERP_MAX_USD = 0.005;          // per SERP call (cloro 0.0028, the fallback 0.0042)
export const PAGE_MAX_USD = 0.003;          // per page read
export const RESEARCH_MAX_USD = 0.06;       // per buildResearch / serpOverview, before the linking-site lookups
export const LINKS_MAX_USD = 0.004;         // per site's linking-sites summary (the cheapest supplier, ~$0.0025)
export const CHECK_MAX_USD = 0.065;         // per checkPage (research + the page itself)

/** brief = the top 10 read for a keyword (search results, up to 10 pages, each site's linking sites; the same work for
 *  "Write brief", "Refresh it now" and "Check it against the top 10"). readPage = one page read from a link. */
export type SearchCostKind = "brief" | "readPage";
type Cost = { usual: number; low: number; high: number; max: number; what: string };
export const SEARCH_COSTS: Record<SearchCostKind, Cost> = {
  // Search results ~$0.003, 10 page reads ~$0.02, linking sites ~$0.025 (kept a month, so often less).
  brief: { usual: 0.04, low: 0.02, high: 0.06, max: Math.round((RESEARCH_MAX_USD + LINKS_MAX_USD * 10) * 1000) / 1000, what: "Reads the top 10 results, their pages and how many sites link to each" },
  readPage: { usual: PAGE_MAX_USD, low: PAGE_MAX_USD, high: PAGE_MAX_USD, max: PAGE_MAX_USD, what: "Reads the page at your link" },
};

/** "usually $0.04" and its hover: the range, the cap, and that you pay what it really costs. */
export function costLine(kind: SearchCostKind): { text: string; hover: string } {
  const c = SEARCH_COSTS[kind];
  const range = c.low < c.high ? `Usually ${money(c.low)}–${money(c.high)}, never more than ${money(c.max)}` : `At most ${money(c.max)}`;
  return { text: `About ${money(c.usual)}`, hover: `${c.what}. ${range}. You pay what it really costs; History shows it.` };
}

/** " · cost $0.031" for a page's History line, when the server said what a run cost; "" when it didn't. */
export function spent(usd: unknown): string {
  const n = Number(usd);
  return usd === undefined || usd === null || !Number.isFinite(n) ? "" : ` · cost ${money(n)}`;
}
