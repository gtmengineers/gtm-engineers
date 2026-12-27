// Demo (Fernway) Search Console searches and suggestion inputs, so Performance › Keywords, the AI prompt suggestions
// and the keyword starters show something real-looking without a connection. Live never uses this file: it reads the
// company's own Search Console (warehouse first) on the server.
import { explore } from "./competitors";
import { demoCompetitors, demoSitePages } from "./demo";
import type { SuggestInput } from "./suggest";
import type { State } from "./types";

export type GLine = { key: string; clicks: number; impressions: number; ctr: number; position: number; dClicks: number | null; dPosition: number | null };
const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };

// Searches people typed that aren't any page's main keyword, as Search Console lists them (28 days).
const EXTRA: [string, number, number][] = [
  ["how to track contract renewals", 1900, 7.4], ["what is clm software", 2400, 12.8], ["best contract management software for small business", 3100, 9.6],
  ["ironclad alternative", 880, 16.2], ["pandadoc vs docusign for contracts", 640, 22.5], ["contract renewal tracker spreadsheet", 1300, 6.1],
  ["how to organize contracts", 1100, 13.9], ["contract approval process", 720, 8.2], ["fernway", 410, 1.1], ["fernway login", 180, 1.0],
  ["free nda template", 2600, 27.3], ["what is a master service agreement", 1500, 31.0], ["contract lifecycle management for startups", 520, 18.4],
  ["auto renewal clause", 950, 14.6], ["e-signature free", 2100, 24.8], ["how long to keep contracts", 600, 10.7],
];
const ctrAt = (p: number) => (p <= 3 ? 0.18 : p <= 10 ? 0.04 : p <= 20 ? 0.008 : 0.002);
const SCALE: Record<string, number> = { "7d": 0.25, "28d": 1, "3m": 3.2, "16m": 16 };

/** Fernway's Search Console searches for a range, with change vs the period before (none for 16 months: Google keeps
 *  no older data, so there's nothing fair to compare with). */
export function demoQueries(range = "28d"): GLine[] {
  const k = SCALE[range] ?? 1, cmp = range !== "16m";
  const rows: GLine[] = [
    ...demoSitePages().map((p) => ({ q: p.keyword, im: p.impressions, pos: p.position ?? 45 })),
    ...EXTRA.map(([q, im, pos]) => ({ q, im, pos })),
  ].map(({ q, im, pos }) => {
    const impressions = Math.round(im * k), clicks = Math.round(impressions * ctrAt(pos));
    const swing = ((hash(q) % 41) - 18) / 100;
    return { key: q, clicks, impressions, ctr: impressions ? Math.round((clicks / impressions) * 1000) / 10 : 0, position: pos,
      dClicks: cmp ? Math.round(clicks * swing) : null, dPosition: cmp ? Math.round((((hash(q + "p") % 31) - 15) / 10) * 10) / 10 : null };
  });
  return rows.sort((a, b) => b.clicks - a.clicks || b.impressions - a.impressions);
}

/** What the suggestions read, from the demo workspace. */
export function demoSuggestInput(s: State): SuggestInput {
  // Tracked competitors first, then suggested ones (and the demo's own before setup finds them).
  const on = [...(s.competitors.length ? s.competitors : demoCompetitors())].sort((a, b) => Number(b.on) - Number(a.on)).map((c) => c.domain);
  const rivalKeywords = on.slice(0, 3).flatMap((d) => explore(s, d).rows.filter((r) => (r.you === null || r.you > 3) && !r.keyword.includes(d.split(".")[0]!)).sort((a, b) => b.volume - a.volume).slice(0, 4).map((r) => ({ keyword: r.keyword, domain: d, volume: r.volume })));
  return {
    company: s.context?.company ?? "Fernway", site: s.context?.site ?? "fernway.io", offerings: s.context?.offerings ?? [], buyers: s.context?.buyers ?? "",
    competitors: on, queries: demoQueries("28d"), topics: s.topics.filter((t) => t.on).map((t) => t.name),
    // The ICPs set up in onboarding when there are any (QA2: suggestions said "From your ICP: Software" after the
    // buyer picked Legal services), else the demo company's own.
    icp: (() => { const icps = s.onboard?.icps ?? []; const titles = [...new Set(icps.flatMap((x) => x.titles))].slice(0, 4); const industries = [...new Set(icps.flatMap((x) => x.industries ?? []))].slice(0, 3);
      return { titles: titles.length ? titles : ["Head of Operations", "General Counsel"], industries: industries.length ? industries : icps.length ? [] : ["Software"], pains: ["Missed contract renewals", "Contracts lost in email", "Slow approvals"] }; })(),
    rivalKeywords, existing: s.prompts.map((p) => p.text),
  };
}
