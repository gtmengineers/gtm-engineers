// Suggestions built from what we already know about the company: AI visibility prompts and keyword research
// starters. Fixed templates over the company's own words (what it sells, who buys, its competitors, its Search
// Console searches, its plan); nothing is written by our AI and nothing is bought. Pure, so the demo builds them in
// the browser and live builds them on the server (/api/search/suggest) from the same function.
/** A competitor domain as a name ("pandadoc.com" → "PandaDoc"); same names as lib/competitors.ts, without its demo data. */
const nameOf = (d: string) => ({ "pandadoc.com": "PandaDoc", "contractworks.com": "ContractWorks", "spotdraft.com": "SpotDraft", "clickup.com": "ClickUp", "hubspot.com": "HubSpot", "monday.com": "Monday.com", "github.com": "GitHub", "youtube.com": "YouTube", "linkedin.com": "LinkedIn" } as Record<string, string>)[d] ?? (d.split(".")[0] ?? d).replace(/^./, (c) => c.toUpperCase());

export type SuggestInput = {
  company: string;
  site: string;
  offerings: string[];
  buyers: string;
  competitors: string[];
  /** Search Console searches, with clicks, impressions and position (last 28 days). */
  queries: { key: string; clicks: number; impressions: number; position: number }[];
  topics: string[];
  icp: { titles: string[]; industries: string[]; pains: string[] };
  /** Keywords competitors rank for that we already have (competitor research). */
  rivalKeywords: { keyword: string; domain: string; volume: number }[];
  existing: string[];
  year?: number;
};
export type PromptSuggestion = { text: string; from: string };
export type KeywordStarter = { keyword: string; group: "products" | "close" | "rivals" | "problems"; why: string };

const clean = (t: string) => t.replace(/\s+/g, " ").replace(/[.;:!]+$/, "").trim();
const low = (t: string) => (/^[A-Z]{2,}/.test(t) ? t : t.charAt(0).toLowerCase() + t.slice(1));
const cap = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
const words = (t: string) => t.split(/\s+/).filter(Boolean).length;
const key = (t: string) => t.toLowerCase().replace(/[^a-z0-9]+/g, " ").trim();
const QUESTION = /^(how|what|why|which|who|when|where|is|are|can|do|does|should|best|top|cheapest)\b|\b(vs|versus|alternatives?|compared?|comparison)\b|\b(reviews|pricing)$/i;

/** The buyer in a few words: an ICP title, else the start of "who buys" from the site read. */
export function buyerOf(i: Pick<SuggestInput, "buyers" | "icp">): string {
  const t = i.icp.titles.find((x) => words(x) <= 4);
  if (t) return low(t.replace(/^(head|director|vp|vice president) of /i, "") ) + " teams";
  const b = clean(i.buyers.split(/[,(]| at | who | with | without /i)[0] ?? "");
  return b && words(b) <= 6 ? low(b) : "small teams";
}

/** 20–25 prompts a buyer might type into ChatGPT, each with where it came from. Existing prompts are left out. */
export function suggestPrompts(i: SuggestInput, max = 25): PromptSuggestion[] {
  const year = i.year ?? new Date().getFullYear();
  const buyer = buyerOf(i);
  const products = i.offerings.map(clean).filter((o) => o && words(o) <= 6).slice(0, 4);
  const rivals = i.competitors.map(nameOf).filter(Boolean).slice(0, 5);
  const me = i.company.trim() || nameOf(i.site);
  const industry = i.icp.industries[0];
  const out: PromptSuggestion[] = [];
  const add = (text: string, from: string) => out.push({ text: cap(clean(text)) + (/^(how|what|why|which|who|when|where|is|are|can|do|does|should)\b/i.test(text) ? "?" : ""), from });

  for (const p of products) {
    add(`What's the best ${low(p)} for ${buyer}`, `From what you sell: ${p}`);
    add(`Top ${low(p)} tools in ${year}`, `From what you sell: ${p}`);
  }
  if (products[0] && industry) add(`Which ${low(products[0])} do ${low(industry)} companies use`, `From your ICP: ${industry}`);
  for (const r of rivals.slice(0, 4)) add(`Best alternative to ${r} for ${buyer}`, `Buyers comparing you with ${r}`);
  for (const r of rivals.slice(0, 3)) add(`${me} vs ${r}`, `Buyers comparing you with ${r}`);
  if (rivals.length >= 2) add(`${rivals[0]} vs ${rivals[1]} for ${buyer}`, `Buyers comparing ${rivals[0]} and ${rivals[1]}`);
  // Search Console searches that read like a question or a comparison, as people typed them; not brand searches.
  const brand = key(me).split(" ")[0] ?? "";
  const qs = i.queries.filter((q) => QUESTION.test(q.key) && words(q.key) >= 3 && (!brand || !key(q.key).includes(brand)))
    .sort((a, b) => b.impressions - a.impressions).slice(0, 6);
  for (const q of qs) add(q.key, "From your Search Console");
  for (const pain of i.icp.pains.map(clean).filter((p) => p && words(p) <= 8).slice(0, 3)) add(`How do ${buyer} fix ${low(pain)}`, "From your buyers' problems");
  for (const t of i.topics.map((x) => clean(x.replace(/\s*\(core\)/i, ""))).filter(Boolean).slice(0, 4)) add(`How should ${buyer} handle ${low(t)}`, `From your plan: ${t}`);
  // More of the same kinds, so a company with little data still gets about 20.
  for (const p of products.slice(0, 3)) add(`Cheapest ${low(p)} for ${buyer}`, `From what you sell: ${p}`);
  for (const r of rivals.slice(0, 2)) add(`Is ${r} worth it for ${buyer}`, `Buyers weighing up ${r}`);

  const seen = new Set(i.existing.map(key));
  const res: PromptSuggestion[] = [];
  for (const s of out) { const k = key(s.text); if (!k || seen.has(k)) continue; seen.add(k); res.push(s); }
  // Mixed, so the first few show every kind (what you sell, competitors, Search Console, problems, plan), then the rest.
  const kind = (f: string) => f.split(/[:]| with | and /)[0]!;
  const groups = new Map<string, PromptSuggestion[]>();
  for (const s of res) groups.set(kind(s.from), [...(groups.get(kind(s.from)) ?? []), s]);
  const mixed: PromptSuggestion[] = [];
  for (let i = 0; mixed.length < res.length; i++) for (const g of groups.values()) if (g[i]) mixed.push(g[i]!);
  return mixed.slice(0, max);
}

/** Starter chips for Keyword research before anything is typed: up to `per` in each group. */
export function keywordStarters(i: SuggestInput, per = 3): KeywordStarter[] {
  const out: KeywordStarter[] = [];
  const seen = new Set<string>();
  const push = (keyword: string, group: KeywordStarter["group"], why: string) => { const k = key(keyword); if (!k || seen.has(k) || words(k) > 7) return; seen.add(k); out.push({ keyword: clean(keyword).toLowerCase(), group, why }); };
  i.offerings.map(clean).filter(Boolean).slice(0, per).forEach((o) => push(o, "products", "What you sell"));
  // "Just off page one": your own searches at positions 4–20, most impressions first.
  i.queries.filter((q) => q.position > 3 && q.position <= 20).sort((a, b) => b.impressions - a.impressions).slice(0, per)
    .forEach((q) => push(q.key, "close", `Position ${q.position.toFixed(1)} · ${q.impressions.toLocaleString("en-US")} impressions`));
  i.rivalKeywords.slice().sort((a, b) => b.volume - a.volume).filter((r) => !seen.has(key(r.keyword))).slice(0, per)
    .forEach((r) => push(r.keyword, "rivals", `${nameOf(r.domain)} ranks for it`));
  i.icp.pains.map(clean).filter((p) => p && words(p) <= 5).slice(0, per).forEach((p) => push(p, "problems", "Your buyers' problem"));
  return out;
}

export const STARTER_GROUPS: [KeywordStarter["group"], string][] = [["products", "Your products"], ["close", "Close to page one"], ["rivals", "Competitors rank for"], ["problems", "Your buyers' problems"]];
