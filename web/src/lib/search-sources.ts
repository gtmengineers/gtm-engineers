// Which data tools a Search run took, for the screens (SPEC decision 1 — owner).
//
// The rule: name the underlying tools — DataForSEO, Ahrefs, Serpstat, the one that refused and the backup that
// answered — each with its cost, the way the old Search does (components/sources.tsx, the Recommendations plan
// line). Never name where we buy that data: the gateway, treg, or any reseller. `check:vendors` enforces both.
//
// Live: every finished search job already carries `result.sources` (pipeline/search/jobs.ts folds the real
// attempts). Demo: `demoSources` makes the same shape from the made-up Fernway data, so the demo shows a real
// chain — including a refused provider and the backup that answered — without a paid call.
import type { PlanSources, SourceStep } from "./types";

/** Total dollars across a chain, including the steps that cost nothing. */
export const sourcesTotal = (steps: SourceStep[]) => Math.round(steps.reduce((n, x) => n + x.usd, 0) * 1e6) / 1e6;

/** Which tools answered, in order, without repeats: "DataForSEO, Ahrefs". */
export const toolsAnswered = (steps: SourceStep[]) => [...new Set(steps.filter((s) => s.outcome === "answered").map((s) => s.provider))];

const hash = (s: string) => { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) | 0; return Math.abs(h); };
const usd = (n: number) => Math.round(n * 1e6) / 1e6;

/** The brief's chain for a keyword in the demo. Deterministic, so the same page shows the same chain every time.
 *  Every fourth keyword has a provider out of capacity and its backup answering, so the failed path is walkable. */
export function demoSources(keyword: string, serpRows = 10): PlanSources {
  const h = hash(keyword);
  const failing = h % 4 === 0;
  const steps: SourceStep[] = [];
  if (failing) {
    steps.push({ provider: "Serpstat", what: "the top 10", outcome: "refused", reason: "out of capacity", usd: 0, calls: 1 });
    steps.push({ provider: "DataForSEO", what: "the top 10", outcome: "answered", usd: usd(0.0036 + (h % 7) * 0.0002), rows: serpRows, calls: 1 });
  } else {
    steps.push({ provider: "DataForSEO", what: "the top 10", outcome: "answered", usd: usd(0.0036 + (h % 7) * 0.0002), rows: serpRows, calls: 1 });
  }
  steps.push({ provider: "Ahrefs", what: "site strength and links", outcome: "answered", usd: usd(0.012 + (h % 5) * 0.001), rows: serpRows, calls: 1 });
  steps.push({ provider: "DataForSEO", what: "search volumes", outcome: "answered", usd: usd(0.0048 + (h % 3) * 0.0004), rows: 12 + (h % 9), calls: 1 });
  steps.push({ provider: "Crawl4AI", what: "pages read", outcome: "answered", usd: usd(0.003 * Math.max(1, serpRows - 2)), rows: Math.max(1, serpRows - 2), calls: Math.max(1, serpRows - 2) });
  return { steps, line: backupLineOf(steps) };
}

/** The keyword plan's chain in the demo: more tools, one of them out of capacity. */
export function demoPlanSources(site: string, keywords: number): PlanSources {
  const h = hash(site || "fernway.io");
  const steps: SourceStep[] = [
    { provider: "DataForSEO", what: "keyword ideas", outcome: "answered", usd: usd(0.042 + (h % 6) * 0.002), rows: keywords, calls: 2 },
    { provider: "Serpstat", what: "related searches", outcome: "refused", reason: "out of capacity", usd: 0, calls: 1 },
    { provider: "AnyAPI", what: "related searches", outcome: "answered", usd: usd(0.0085 + (h % 4) * 0.0005), rows: Math.round(keywords * 0.4), calls: 1 },
    { provider: "Ahrefs", what: "competitor rankings", outcome: "answered", usd: usd(0.064 + (h % 5) * 0.003), rows: Math.round(keywords * 0.7), calls: 1 },
    { provider: "SE Ranking", what: "difficulty", outcome: "answered", usd: usd(0.018 + (h % 3) * 0.002), rows: keywords, calls: 1 },
  ];
  return { steps, line: backupLineOf(steps) };
}

/** "Serpstat was out of capacity; AnyAPI and DataForSEO answered", or null when nothing refused.
 *  The same wording as pipeline/engine/providers/attempts.ts, kept here so the browser needs no server import. */
export function backupLineOf(steps: SourceStep[]): string | null {
  const refused = [...new Set(steps.filter((s) => s.outcome === "refused").map((s) => s.provider))];
  if (!refused.length) return null;
  const answered = [...new Set(steps.filter((s) => s.outcome === "answered" && !refused.includes(s.provider)).map((s) => s.provider))];
  const list = (xs: string[]) => (xs.length <= 1 ? xs.join("") : `${xs.slice(0, -1).join(", ")} and ${xs.at(-1)}`);
  return `${list(refused)} ${refused.length === 1 ? "was" : "were"} out of capacity${answered.length ? `; ${list(answered)} answered` : ""}`;
}

/** The page-vs-top-10 check's chain in the demo: today's top 10, then your page and the top pages read.
 *  Every third page walks the refused path, so "a provider refused and its backup answered" is reachable here too. */
export function demoPageCheckSources(url: string, keyword: string, topPages = 5): PlanSources {
  const h = hash(`${url}|${keyword}`);
  const failing = h % 3 === 0;
  const steps: SourceStep[] = [];
  if (failing) steps.push({ provider: "SE Ranking", what: "today's top 10", outcome: "refused", reason: "out of capacity", usd: 0, calls: 1 });
  steps.push({ provider: "DataForSEO", what: "today's top 10", outcome: "answered", usd: usd(0.0036 + (h % 7) * 0.0002), rows: 10, calls: 1 });
  steps.push({ provider: "Crawl4AI", what: "your page and the top pages read", outcome: "answered", usd: usd(0.003 * (topPages + 1)), rows: topPages + 1, calls: topPages + 1 });
  return { steps, line: backupLineOf(steps) };
}

/** The competitor read's chain in the demo: Google for each watched site, their links, their pages. */
export function demoCompetitorSources(domains: string[], markets = 1): PlanSources {
  const sites = Math.max(1, domains.length) * Math.max(1, markets);
  const steps: SourceStep[] = [
    { provider: "DataForSEO", what: "what each site ranks for", outcome: "answered", usd: usd(0.085 * sites), rows: 400 * sites, calls: sites },
    { provider: "Serpstat", what: "their top pages", outcome: "refused", reason: "out of capacity", usd: 0, calls: 1 },
    { provider: "Ahrefs", what: "their top pages and links", outcome: "answered", usd: usd(0.072 * sites), rows: 40 * sites, calls: sites },
    { provider: "Crawl4AI", what: "how their sites are built", outcome: "answered", usd: usd(0.012 * sites), rows: 8 * sites, calls: sites },
  ];
  return { steps, line: backupLineOf(steps) };
}

/** A paid run in the demo's money history: what it was for, when, what it cost, and the tools it ran on. */
export type DemoCharge = { id: string; at: string; what: string; usd: number; sources: PlanSources };

/** This month's paid runs for the demo company, newest first — the same shape the live history returns, so the
 *  Spend card names the tools either way. Dates are relative to today, so the demo is never stale. */
export function demoMonthCharges(site = "fernway.io", today = new Date()): DemoCharge[] {
  const day = (back: number) => { const d = new Date(today); d.setDate(d.getDate() - back); return d < new Date(today.getFullYear(), today.getMonth(), 1) ? new Date(today.getFullYear(), today.getMonth(), 1) : d; };
  const plan = demoPlanSources(site, 42);
  const comp = demoCompetitorSources(["clearcontract.com", "paperless-legal.com"], 1);
  const brief = demoSources("contract management software", 10);
  const check = demoPageCheckSources("/guides/contract-renewal", "contract renewal");
  return [
    { id: "demo-brief", at: day(1).toISOString(), what: "Research for a brief", usd: sourcesTotal(brief.steps), sources: brief },
    { id: "demo-check", at: day(3).toISOString(), what: "Scored a page against the top 10", usd: sourcesTotal(check.steps), sources: check },
    { id: "demo-competitors", at: day(9).toISOString(), what: "Competitor research", usd: sourcesTotal(comp.steps), sources: comp },
    { id: "demo-plan", at: day(14).toISOString(), what: "Keyword plan", usd: sourcesTotal(plan.steps), sources: plan },
  ];
}
