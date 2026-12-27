// Types only, from pipeline/search/serp (the server code stays on the Rust server). Made by scripts/extract-types.mjs.
import type { SerpRow, Research } from "@/lib/types";

// ---- 4. SERP analyzer ------------------------------------------------------------------------------------------------
/** One row of Tools › SERP analyzer's factor chart and On-page tab (components/audit-tools.tsx AnalyzeSearch). */
export type SerpFactorRow = SerpRow & {
  hid: number; images: number; titleLength: number; load: number; h2: number; exact: number; partial: number;
  density: number; aboveFold: number; links: number; altKw: number; score: number;
};

/** Its "Top 10" table (TopTable). Strength, links, traffic and keywords need other lookups: 0 until those are joined. */
export type SerpTopRow = { pos: number; domain: string; url: string; title: string; mine: boolean; readable: boolean; strength: number | null; refDomains: number | null; traffic: number; keywords: number; words: number; score: number };

export type SerpOverview = { keyword: string; research: Research; rows: SerpFactorRow[]; top: SerpTopRow[]; mine: number | null };
