// @demo-data — read only by lib/data/demo/ads.ts.
import type { MediaWorkRow } from "@/contracts/linkedin";
// Ads demo data (Fernway, made up). Google Ads account "Fernway US" (123-456-7890), read as ads@fernway.io; competitors
// ironclad.com, linksquares.com, spotdraft.com. Last 30 days: $1,240 spent, 382 clicks (3.1% CTR), 14 conversions.

export type Campaign = { id: string; name: string; status: "Enabled" | "Paused"; type: string; budget: number; impr: number; clicks: number; cpc: number; cost: number; conv: number };
export const CAMPAIGNS: Campaign[] = [
  { id: "c1", name: "Brand · Fernway", status: "Enabled", type: "Search", budget: 20, impr: 2140, clicks: 168, cpc: 1.1, cost: 184.8, conv: 7 },
  { id: "c2", name: "CLM software", status: "Enabled", type: "Search", budget: 40, impr: 6210, clicks: 142, cpc: 4.8, cost: 681.6, conv: 5 },
  { id: "c3", name: "Contract renewals", status: "Enabled", type: "Search", budget: 25, impr: 3120, clicks: 58, cpc: 5.2, cost: 301.6, conv: 2 },
  { id: "c4", name: "Clause library", status: "Paused", type: "Search", budget: 15, impr: 853, clicks: 14, cpc: 5.14, cost: 72, conv: 0 },
];
export const RANGE_SCALE: Record<string, number> = { "7": 0.24, "30": 1, "90": 2.85 };


export const AD_GROUPS = [
  { name: "CLM software", status: "Enabled", clicks: 71, impr: 2980, cost: 340.8, conv: 3 },
  { name: "Contract management tools", status: "Enabled", clicks: 48, impr: 2240, cost: 230.4, conv: 2 },
  { name: "CLM for small teams", status: "Enabled", clicks: 23, impr: 990, cost: 110.4, conv: 0 },
];
export const KEYWORDS = [
  { kw: "clm software", match: "Phrase", qs: 7, clicks: 38, cpc: 4.9, conv: 2 },
  { kw: "[contract lifecycle management software]", match: "Exact", qs: 8, clicks: 22, cpc: 5.4, conv: 1 },
  { kw: "contract management tool", match: "Phrase", qs: 6, clicks: 27, cpc: 4.1, conv: 1 },
  { kw: "[clm for small business]", match: "Exact", qs: 5, clicks: 11, cpc: 3.8, conv: 0 },
  { kw: "contract software", match: "Phrase", qs: 4, clicks: 19, cpc: 5.6, conv: 0 },
];
export const SEARCH_TERMS = [
  { term: "best clm software for small legal team", clicks: 9, cost: 41.2, conv: 1, kind: "good" },
  { term: "free contract template", clicks: 12, cost: 38.4, conv: 0, kind: "bad" },
  { term: "clm software pricing", clicks: 7, cost: 33.6, conv: 1, kind: "good" },
  { term: "contract management jobs", clicks: 5, cost: 19.5, conv: 0, kind: "bad" },
  { term: "ironclad alternative", clicks: 4, cost: 22.8, conv: 1, kind: "good" },
];

export type Idea = { kw: string; vol: number; comp: "Low" | "Medium" | "High"; low: number; high: number; fit: number; by: string[]; state: "review" | "plan" | "discarded" };
export const IDEAS: Idea[] = [
  { kw: "ironclad alternative", vol: 590, comp: "Medium", low: 4.2, high: 11.8, fit: 0.94, by: ["linksquares.com", "spotdraft.com"], state: "review" },
  { kw: "clm software", vol: 2900, comp: "High", low: 5.1, high: 16.4, fit: 0.91, by: ["ironclad.com", "linksquares.com", "spotdraft.com"], state: "review" },
  { kw: "contract lifecycle management software", vol: 1900, comp: "High", low: 6.3, high: 19.2, fit: 0.9, by: ["ironclad.com", "linksquares.com"], state: "plan" },
  { kw: "linksquares pricing", vol: 210, comp: "Low", low: 3.1, high: 8.9, fit: 0.88, by: ["ironclad.com"], state: "review" },
  { kw: "contract renewal software", vol: 480, comp: "Medium", low: 3.9, high: 10.7, fit: 0.86, by: ["spotdraft.com"], state: "plan" },
  { kw: "clause library software", vol: 170, comp: "Low", low: 2.8, high: 7.4, fit: 0.84, by: ["linksquares.com"], state: "review" },
  { kw: "contract management for small business", vol: 720, comp: "Medium", low: 3.4, high: 9.6, fit: 0.81, by: [], state: "review" },
  { kw: "ai contract review", vol: 1300, comp: "High", low: 4.8, high: 14.1, fit: 0.62, by: ["spotdraft.com", "ironclad.com"], state: "review" },
  { kw: "contract management", vol: 8100, comp: "High", low: 4.4, high: 13.2, fit: 0.48, by: ["ironclad.com"], state: "review" },
  { kw: "legal ops software", vol: 390, comp: "Medium", low: 3.6, high: 9.9, fit: 0.55, by: [], state: "review" },
  { kw: "free contract template", vol: 14800, comp: "Low", low: 0.8, high: 2.9, fit: 0.12, by: [], state: "discarded" },
  { kw: "contract law jobs", vol: 2400, comp: "Low", low: 0.6, high: 1.8, fit: 0.05, by: [], state: "discarded" },
];

export type PlanGroup = { name: string; kws: string[]; page: "live" | "draft" | "none"; broad?: boolean };
export type PlanCampaign = { name: string; kind: string; budget: number; groups: PlanGroup[] };
export const PLAN: PlanCampaign[] = [
  { name: "Ironclad alternatives", kind: "Competitor · ironclad.com", budget: 40, groups: [
    { name: "Ironclad alternative", kws: ["ironclad alternative", "[ironclad alternatives]", "ironclad competitors"], page: "live" },
    { name: "Ironclad pricing", kws: ["ironclad pricing", "[ironclad cost]"], page: "live" },
    { name: "Ironclad vs", kws: ["ironclad vs linksquares", "ironclad vs docusign clm"], page: "live" },
  ] },
  { name: "LinkSquares alternatives", kind: "Competitor · linksquares.com", budget: 40, groups: [
    { name: "LinkSquares alternative", kws: ["linksquares alternative", "linksquares competitors"], page: "live" },
    { name: "LinkSquares pricing", kws: ["linksquares pricing", "[linksquares cost]"], page: "draft" },
  ] },
  { name: "Contract management software", kind: "Generic", budget: 40, groups: [
    { name: "CLM software", kws: ["clm software", "[contract lifecycle management software]", "clm tools"], page: "live" },
    { name: "Contract renewals", kws: ["contract renewal software", "contract renewal tracking"], page: "live" },
    { name: "Clause library", kws: ["clause library software", "contract clause library"], page: "draft" },
    { name: "Small teams", kws: ["contract management for small business", "contract management", "legal ops software"], page: "live", broad: true },
  ] },
];
export const NEGATIVES = ["free", "template", "jobs", "salary", "course", "law school", "pdf", "sample", "definition", "word doc"];

export const FORECAST = [
  { c: "Ironclad alternatives", budget: 40, clicks: 214, impr: 5100, cost: 1180, conv: 9 },
  { c: "LinkSquares alternatives", budget: 40, clicks: 168, impr: 3900, cost: 1090, conv: 7 },
  { c: "Contract management software", budget: 40, clicks: 251, impr: 9800, cost: 1205, conv: 8 },
];

export const RSA = {
  group: "Ironclad alternative", url: "fernway.io/lp/ironclad-alternative", path: ["ironclad", "alternative"],
  headlines: ["An Ironclad Alternative", "Contract Software for 50–500", "Every Renewal Date in One List", "Set Up in a Day, Not a Quarter", "Clause Search in 3 Seconds", "SOC 2 Type II Certified", "See Fernway in 20 Minutes", "No Implementation Fees", "Move Your Contracts in a Week", "Flags Before the Notice Window", "Built for Legal and Ops Teams", "Plans From $12 a User", "Brightwell Cut Misses to Zero", "Try Fernway Free for 14 Days", "Book a Demo Today"],
  descriptions: ["Fernway tracks every renewal and flags risky clauses before the notice window closes.", "Small legal and ops teams switch from Ironclad in a week. SOC 2 Type II. No setup fees.", "Search 4,000 contracts by what they say. Owners get reminders by email, not a PDF.", "See how Brightwell Legal cut missed renewals to zero in 3 months. Book a 20-minute demo."],
};

export const META_WEEKS = [
  { w: "Nov 9", spend: 210, leads: 4, best: "SOC 2 in a day", worst: "Clause chaos" },
  { w: "Nov 16", spend: 245, leads: 5, best: "SOC 2 in a day", worst: "Clause chaos" },
  { w: "Nov 23", spend: 238, leads: 6, best: "0 missed renewals", worst: "Clause chaos" },
  { w: "Nov 30", spend: 252, leads: 5, best: "SOC 2 in a day", worst: "Clause chaos" },
];
export const META_ADS = [
  { name: "SOC 2 in a day", set: "Legal ops US", budget: 30, spend: 246, leads: 6, status: "Active" },
  { name: "0 missed renewals", set: "Legal ops US", budget: 25, spend: 198, leads: 5, status: "Active" },
  { name: "Clause chaos", set: "Ops leads, agencies", budget: 20, spend: 284, leads: 2, status: "Active" },
  { name: "Renewals you can see coming", set: "Legal ops US", budget: 20, spend: 120, leads: 3, status: "Active" },
  { name: "Find any clause in 3 seconds", set: "Ops leads, agencies", budget: 15, spend: 97, leads: 2, status: "Paused" },
];
export const CHANGES = [
  { t: "Raised “SOC 2 in a day” $25 → $30/day", when: "Thu 9:12 AM", by: "You approved", st: "Done" },
  { t: "Paused “Find any clause in 3 seconds” ($97 per lead)", when: "Wed 2:00 PM", by: "You approved", st: "Done" },
  { t: "Uploaded “Renewals you can see coming” paused", when: "Mon 11:40 AM", by: "Sarah", st: "Done" },
  { t: "Start “Clause chaos v2” at $20/day", when: "Mon 11:42 AM", by: "Queued", st: "Failed", why: "Meta said: the Page isn't linked to the ad account" },
];

export const PAST_PLANS = [
  { name: "Competitor keywords · Dec 6", when: "Today", sum: "3 campaigns · 9 ad groups · 186 keywords", cost: "$0.88", st: "In progress" },
  { name: "Brand protection · Nov 20", when: "Nov 20", sum: "1 campaign · 2 ad groups · 14 keywords", cost: "", st: "Created paused" },
  { name: "Renewals push · Oct 28", when: "Oct 28", sum: "1 campaign · 3 ad groups · 41 keywords", cost: "$0.31", st: "Created, live" },
];

/** What the agent is doing (Work panel, Waiting on you, needs-you count): served as `ads.home`. */
export const WORK: MediaWorkRow[] = [
  { id: "n1", group: "needs", title: "Create 3 paused campaigns in Fernway US", sub: "$120/day total · checked with Google · since 2:40 PM", primary: { label: "Review campaigns", open: "planner:create" } },
  { id: "w1", group: "waiting", who: "Marcus", title: "Marcus reviews the LinkSquares keywords", sub: "Waiting for Marcus since Fri 3:10 PM · reminded today 9:00" },
  { id: "s1", group: "scheduled", title: "Read Google Ads campaigns", sub: "Every 15 minutes" },
  { id: "s2", group: "scheduled", title: "Media buyer check", sub: "Every hour · 6 Meta ads · target $60 per lead", primary: { label: "Run now" } },
  { id: "d1", group: "done", title: "Keyword plan built: Competitor keywords", sub: "812 keywords · $0.88 (SpyFu, DataForSEO) · Sun 9:40 AM" },
  { id: "d2", group: "done", title: "Raised “SOC 2 in a day” to $30/day", sub: "You approved · Thu 9:12 AM" },
  { id: "d3", group: "done", title: "Paused “Find any clause in 3 seconds”", sub: "$97 per lead · you approved · Wed" },
];
