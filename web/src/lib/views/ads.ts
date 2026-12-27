// Ads's views worked out from its data, once, for the demo and the server (lib/views/search.ts explains the
// pattern). Moved from lib/data/demo/ads.ts unchanged: the demo passes the fixtures, the server passes the company's
// warehouse records of the same names (pipeline/views/areas.ts).
import type { TCol, TRow } from "@/components/agent-ui/kit/table/types";
import { num, pct, usd } from "@/app/agent/ads/_ui/format";
import type { AdsCard, AdsSearchTerm } from "@/contracts/ads";
import type { TablePage } from "@/contracts/shape";
import type { Campaign } from "@/app/agent/ads/_ui/data";
import type { ProfileSpec } from "@/components/agent-ui/kit/profile";
import type { AreaDef, Toolkit } from "./toolkit";
import { mediaKit } from "./media";

export type AdsFixtures = Pick<typeof import("@/app/agent/ads/_ui/data"), "AD_GROUPS" | "CAMPAIGNS" | "CHANGES" | "FORECAST" | "IDEAS" | "KEYWORDS" | "META_ADS" | "META_WEEKS" | "NEGATIVES" | "PAST_PLANS" | "PLAN" | "RANGE_SCALE" | "RSA" | "SEARCH_TERMS" | "WORK"> & { MEDIA_PROFILES: Record<string, ProfileSpec> };

export function buildAds(F: AdsFixtures, tk: Toolkit): AreaDef {
  const { AD_GROUPS, CAMPAIGNS, CHANGES, FORECAST, IDEAS, KEYWORDS, META_ADS, META_WEEKS, NEGATIVES, PAST_PLANS, PLAN, RANGE_SCALE, RSA, SEARCH_TERMS, WORK, MEDIA_PROFILES } = F;
  const { page } = tk;
  const { mediaHome, mediaProfile } = mediaKit(tk, MEDIA_PROFILES);
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;
const col = (id: string, label: string, kind: TCol["kind"] = "text", width = 180, isNum = false): TCol => ({ id, label, kind, width, num: isNum });
function tablePage(name: string, noun: [string, string], columns: TCol[], list: Record<string, string | number>[]): TablePage {
  const rows: TRow[] = list.map((x, i) => ({ id: `r${i + 1}`, cells: Object.fromEntries(Object.entries(x).map(([k, v]) => [k, String(v)])) }));
  return page({ name, noun, total: rows.length, columns }, rows);
}
/** Split a whole number by weights so the parts add up exactly (the remainder goes to the first). */
function split(total: number, weights: number[], money = false): number[] {
  const sum = weights.reduce((a, b) => a + b, 0);
  const parts = weights.map((w) => (money ? Math.round(((total * w) / sum) * 100) / 100 : Math.floor((total * w) / sum)));
  const diff = total - parts.reduce((a, b) => a + b, 0);
  parts[0] = money ? Math.round((parts[0]! + diff) * 100) / 100 : parts[0]! + diff;
  return parts;
}

/* ---------------------------------------------------------------- Google campaigns */

/** What last changed on each Google campaign (the card shows the first). */
const GOOGLE_CHANGES: Record<string, { t: string; when: string }[]> = {
  c1: [{ t: "Added 2 brand keywords", when: "Dec 2" }, { t: "Budget $15 → $20/day", when: "Nov 12" }],
  c2: [{ t: "Budget $30 → $40/day", when: "Nov 26" }, { t: "Added 3 negatives: free, jobs, template", when: "Nov 20" }],
  c3: [],
  c4: [{ t: "Paused by you", when: "Nov 28" }],
};
const SHAPE: Record<string, { groups: [string, number][]; kws: [string, string, number, number][]; ads: [string, string][] }> = {
  c1: { groups: [["Fernway brand", 4], ["Fernway login", 1]], kws: [["fernway", "Phrase", 9, 3], ["[fernway contract software]", "Exact", 9, 2], ["fernway login", "Phrase", 8, 1]],
    ads: [["Fernway · Contract Software for 50–500", "Every renewal date in one list. SOC 2 Type II."], ["Fernway Login · Your Contracts", "Sign in to Fernway and find any clause in 3 seconds."]] },
  c3: { groups: [["Contract renewals", 2], ["Renewal tracking", 1]], kws: [["contract renewal software", "Phrase", 6, 3], ["[contract renewal tracking]", "Exact", 7, 2], ["renewal reminders", "Phrase", 5, 1]],
    ads: [["Never Miss a Contract Renewal", "Fernway flags every renewal before the notice window closes."], ["Renewal Tracking for Small Teams", "Owners get reminders by email. Set up in a day."]] },
  c4: { groups: [["Clause library", 1]], kws: [["clause library software", "Phrase", 6, 2], ["[clause library]", "Exact", 5, 1]],
    ads: [["A Clause Library That Stays Current", "Search 4,000 contracts by what they say."]] },
};
function googleParts(c: Campaign) {
  if (c.id === "c2") return {
    groups: AD_GROUPS.map((a) => ({ name: a.name, status: a.status, clicks: a.clicks, cost: a.cost, conv: a.conv })),
    keywords: KEYWORDS.map((k) => ({ kw: k.kw, match: k.match, qs: k.qs, clicks: k.clicks, cpc: k.cpc, conv: k.conv })),
    terms: SEARCH_TERMS as AdsSearchTerm[],
    ads: [["CLM Software for Small Teams", "Every renewal date in one list. Set up in a day, not a quarter."], ["Contract Management, Minus the Setup", "Move your contracts in a week. No implementation fees."]] as [string, string][],
  };
  const s = SHAPE[c.id]!;
  const w = s.groups.map((g) => g[1]);
  const gc = split(c.clicks, w), gcost = split(c.cost, w, true), gconv = split(c.conv, w);
  const kw = s.kws.map((k) => k[3]);
  const kc = split(c.clicks, kw), kconv = split(c.conv, kw);
  return {
    groups: s.groups.map(([name], i) => ({ name, status: c.status as string, clicks: gc[i]!, cost: gcost[i]!, conv: gconv[i]! })),
    keywords: s.kws.map(([k, match, qs], i) => ({ kw: k, match, qs, clicks: kc[i]!, cpc: c.cpc, conv: kconv[i]! })),
    terms: [] as AdsSearchTerm[],
    ads: s.ads,
  };
}

/* ---------------------------------------------------------------- Meta ad sets */

const META_SETS = [...new Set(META_ADS.map((a) => a.set))];
const setAds = (name: string) => META_ADS.filter((a) => a.set === name);
const sum = <T,>(xs: T[], f: (x: T) => number) => xs.reduce((n, x) => n + f(x), 0);

function cards(): AdsCard[] {
  const last = (id: string) => { const v = GOOGLE_CHANGES[id]?.[0]; return v ? `${v.t.charAt(0).toLowerCase()}${v.t.slice(1)} · ${v.when}` : "none this month"; };
  const google: AdsCard[] = CAMPAIGNS.map((c) => ({
    id: c.id, name: c.name, sub: `Google Ads · ${c.type} · ${usd(c.budget, 0)}/day`, platform: "Google Ads", spend: c.cost, leads: c.conv, on: c.status === "Enabled",
    facts: [
      { label: "Status", text: c.status },
      { label: "Spend", text: `${usd(c.cost)} · last 30 days` },
      { label: "Conversions", text: c.conv ? `${c.conv} · ${usd(c.cost / c.conv)} each` : "none yet" },
      { label: "Clicks", text: `${num(c.clicks)} · CTR ${pct(c.clicks, c.impr)}` },
      { label: "Last change", text: last(c.id) },
    ],
  }));
  const meta: AdsCard[] = META_SETS.map((s, i) => {
    const ads = setAds(s);
    const spend = sum(ads, (a) => a.spend), leads = sum(ads, (a) => a.leads);
    const active = ads.filter((a) => a.status === "Active").length;
    const change = CHANGES.find((c) => ads.some((a) => c.t.includes(a.name)));
    return {
      id: `meta${i + 1}`, name: s, sub: `Meta · ${plural(ads.length, "ad")} · ${usd(sum(ads.filter((a) => a.status === "Active"), (a) => a.budget), 0)}/day`, platform: "Meta", spend, leads, on: active > 0,
      facts: [
        { label: "Status", text: `${active} of ${ads.length} ads running` },
        { label: "Spend", text: `${usd(spend, 0)} · last 4 weeks` },
        { label: "Leads", text: `${leads} · ${usd(spend / Math.max(1, leads))} each` },
        { label: "Last change", text: change ? `${change.t.replace(/“|”/g, "")} · ${change.when.split(" ")[0]}` : "none this month" },
      ],
    };
  });
  return [...google, ...meta];
}

/* ---------------------------------------------------------------- weeks for Results */

// Google Ads by week, oldest first; the last 4 weeks add up to the campaigns' 30-day totals ($1,240, 382 clicks, 14 conv.).
const WEEKS = [["Oct 12", 260, 80, 2], ["Oct 19", 270, 84, 3], ["Oct 26", 281, 86, 3], ["Nov 2", 290, 90, 3], ["Nov 9", 290, 88, 3], ["Nov 16", 305, 94, 3], ["Nov 23", 318, 97, 4], ["Nov 30", 327, 103, 4]]
  .map(([label, cost, clicks, conv]) => ({ label: label as string, cost: cost as number, clicks: clicks as number, conv: conv as number }));

const match = (kw: string) => (/^\[.*\]$/.test(kw) ? "Exact" : "Phrase");
const planRows = () => PLAN.flatMap((c) => c.groups.flatMap((g) => g.kws.map((kw) => ({ kw, campaign: c.name, group: g.name, match: g.broad ? "Broad" : match(kw), page: g.page === "live" ? "Live" : g.page === "draft" ? "Draft" : "None" }))));
const RANGES: Record<string, string> = { "7": "Last 7 days", "30": "Last 30 days", "90": "Last 90 days" };

  const def: AreaDef = {
  views: {
    "ads.home": () => mediaHome(WORK),
    "ads.profile": () => mediaProfile("ads"),
    "ads.campaigns": () => {
      const list = cards();
      const google = list.filter((c) => c.platform === "Google Ads").length;
      return page({ google, meta: list.length - google, total: list.length, on: list.filter((c) => c.on).length, spent: sum(list, (c) => c.spend), results: sum(list, (c) => c.leads), planPrice: "$0.90" }, list);
    },
    "ads.keywordPlan": () => {
      const rows = planRows();
      return page({
        campaigns: new Set(rows.map((r) => r.campaign)).size, groups: new Set(rows.map((r) => `${r.campaign}/${r.group}`)).size, keywords: rows.length,
        draftPages: new Set(rows.filter((r) => r.page === "Draft").map((r) => r.group)).size,
        forecastClicks: sum(FORECAST, (f) => f.clicks), forecastCost: sum(FORECAST, (f) => f.cost), addPrice: "$0.002 a keyword",
      }, rows);
    },
    "ads.results": () => {
      const rows = CAMPAIGNS;
      const cost = sum(rows, (c) => c.cost), clicks = sum(rows, (c) => c.clicks), conv = sum(rows, (c) => c.conv), impr = sum(rows, (c) => c.impr);
      const prev = WEEKS.slice(0, 4).reduce((a, w) => ({ cost: a.cost + w.cost, clicks: a.clicks + w.clicks, conv: a.conv + w.conv }), { cost: 0, clicks: 0, conv: 0 });
      const ch = (now: number, was: number) => Math.round(((now - was) / was) * 100);
      return page({ cost, clicks, conv, impr, costChange: ch(cost, prev.cost), clicksChange: ch(clicks, prev.clicks), convChange: ch(conv, prev.conv), cpaChange: ch(cost / conv, prev.cost / prev.conv), weeks: WEEKS }, rows);
    },
    "ads.report": (params) => {
      const range = String(params.range ?? "30");
      const k = RANGE_SCALE[range] ?? 1;
      const rows = CAMPAIGNS.map((c) => ({ ...c, impr: c.impr * k, clicks: c.clicks * k, cost: c.cost * k, conv: c.conv * k }));
      return page({
        range, rangeLabel: RANGES[range] ?? RANGES["30"]!, count: rows.length, budget: sum(CAMPAIGNS, (c) => c.budget),
        impr: sum(rows, (c) => c.impr), clicks: sum(rows, (c) => c.clicks), cost: sum(rows, (c) => c.cost), conv: sum(rows, (c) => c.conv),
        drill: { groups: AD_GROUPS, keywords: KEYWORDS, terms: SEARCH_TERMS },
      }, rows);
    },
    "ads.meta": () => {
      const spend = sum(META_WEEKS, (w) => w.spend), leads = sum(META_WEEKS, (w) => w.leads);
      return page({ spend, leads, cpl: spend / leads, target: 60, adsCount: META_ADS.length, changesCount: CHANGES.length, ads: META_ADS, changes: CHANGES }, META_WEEKS);
    },
    "ads.variants": () => page({ rsa: RSA, groups: PLAN.flatMap((c) => c.groups.map((g) => g.name)) }),
    "ads.pastPlans": () => page({ count: PAST_PLANS.length }, PAST_PLANS),
    "ads.planner": () => {
      const groups = PLAN.flatMap((c) => c.groups.map((g) => ({ name: g.name, campaign: c.name, page: g.page })));
      return page({
        toReview: 812, goodFits: 214, toCheck: 38, inPlan: 186, discarded: 414, built: "Dec 6, 9:40 AM", buildCost: "$0.88 (SpyFu $0.84, DataForSEO $0.04)",
        ideas: IDEAS, plan: PLAN, negatives: NEGATIVES, negativesTotal: 42,
        organized: { campaigns: 3, groups: 9, keywords: 186, negatives: 42 },
        forecast: FORECAST, forecastTotal: { budget: sum(FORECAST, (f) => f.budget), clicks: sum(FORECAST, (f) => f.clicks), cost: sum(FORECAST, (f) => f.cost), conv: sum(FORECAST, (f) => f.conv) },
        loose: ["clm pricing", "contract repository", "redlining software", "vendor contract tracking", "contract approval workflow"], looseTotal: 12,
        adGroups: groups, livePages: groups.filter((g) => g.page === "live").length, draftPages: groups.filter((g) => g.page === "draft").length,
      });
    },
  },
  things: {
    "ads.campaign": (id) => {
      const c = CAMPAIGNS.find((x) => x.id === id) ?? CAMPAIGNS[1]!;
      const p = googleParts(c);
      const good = p.terms.filter((t) => t.kind === "good").length;
      return page({ campaign: c, ...p, changes: GOOGLE_CHANGES[c.id] ?? [], goodTerms: good, badTerms: p.terms.length - good });
    },
    "ads.metaSet": (id) => {
      const name = META_SETS[Number(id.replace("meta", "")) - 1] ?? META_SETS[0]!;
      const ads = setAds(name);
      const spend = sum(ads, (a) => a.spend), leads = sum(ads, (a) => a.leads);
      const active = ads.filter((a) => a.status === "Active");
      // Weekly results: the account's weeks scaled to this set, rounded so they add up to the set's totals.
      const wSpend = split(spend, META_WEEKS.map((w) => w.spend));
      const wLeads = split(leads, META_WEEKS.map((w) => w.leads));
      return page({
        name, ads, activeCount: active.length, daily: sum(active, (a) => a.budget), spend, leads, shareOfSpend: Math.round((spend / sum(META_ADS, (a) => a.spend)) * 100),
        weeks: META_WEEKS.map((w, i) => ({ w: w.w, spend: wSpend[i]!, leads: wLeads[i]! })),
        sets: META_SETS.map((s) => { const a = setAds(s); return { s, ads: a.length, sp: sum(a, (x) => x.spend), l: sum(a, (x) => x.leads) }; }),
        changes: CHANGES.filter((c) => ads.some((a) => c.t.includes(a.name))),
      });
    },
  },
  lists: {
    "ads.planKeywords": () => tablePage("Google Ads plan: Competitor keywords", ["keyword", "keywords"], [col("kw", "Keyword", "text", 280), col("campaign", "Campaign", "pick", 200), col("group", "Ad group", "text", 200)],
      PLAN.flatMap((c) => c.groups.flatMap((g) => g.kws.map((kw) => ({ kw, campaign: c.name, group: g.name }))))),
  },
  actions: {
    "ads.tool.ideas": (v) => tablePage(`Keyword ideas · ${v.seed}`, ["keyword", "keywords"], [col("kw", "Keyword", "text", 280), col("vol", "Avg. monthly searches", "number", 150, true), col("comp", "Competition", "pick", 110), col("low", "Top of page (low)", "number", 130, true), col("high", "Top of page (high)", "number", 130, true)],
      IDEAS.map((i) => ({ kw: i.kw, vol: i.vol, comp: i.comp, low: `$${i.low.toFixed(2)}`, high: `$${i.high.toFixed(2)}` }))),
    "ads.tool.bids": (v) => tablePage(`Bids · ${v.site}`, ["keyword", "keywords"], [col("kw", "Keyword", "text", 280), col("vol", "Searches", "number", 100, true), col("cpc", "Est. CPC", "number", 100, true)],
      IDEAS.filter((i) => i.by.includes(String(v.site))).map((i) => ({ kw: i.kw, vol: i.vol, cpc: `$${((i.low + i.high) / 2).toFixed(2)}` }))),
    "ads.tool.volume": (v) => tablePage("Search volume", ["keyword", "keywords"], [col("kw", "Keyword", "text", 280), col("vol", "Monthly searches", "number", 140, true)],
      String(v.kws).split(",").map((k, i) => ({ kw: k.trim(), vol: [2900, 320, 880, 140][i % 4]! }))),
  },
};
  return def;
}
