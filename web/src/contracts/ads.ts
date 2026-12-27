// Contracts for the Ads area: the response types its screens read (augmenting contracts/shape.ts) and the runtime
// list used by check:contracts, check:data and -endpoint-list.md.
import type { MediaHomeView, MediaProfileView } from "./linkedin";
import type { Action, AreaContracts, Page, TablePage } from "./shape";

/** A Google Ads campaign as Google reports it (last 30 days unless a range is given). */
export type AdsCampaign = { id: string; name: string; status: "Enabled" | "Paused"; type: string; budget: number; impr: number; clicks: number; cpc: number; cost: number; conv: number };
export type AdsAdGroup = { name: string; status: string; impr?: number; clicks: number; cost: number; conv: number };
export type AdsKeyword = { kw: string; match: string; qs: number; clicks: number; cpc: number; conv: number };
export type AdsSearchTerm = { term: string; clicks: number; cost: number; conv: number; kind: string };
export type AdsMetaAd = { name: string; set: string; budget: number; spend: number; leads: number; status: string };
export type AdsMetaWeek = { w: string; spend: number; leads: number; best: string; worst: string };
export type AdsChange = { t: string; when: string; by: string; st: string; why?: string };
export type AdsIdea = { kw: string; vol: number; comp: "Low" | "Medium" | "High"; low: number; high: number; fit: number; by: string[]; state: "review" | "plan" | "discarded" };
export type AdsPlanGroup = { name: string; kws: string[]; page: "live" | "draft" | "none"; broad?: boolean };
export type AdsPlanCampaign = { name: string; kind: string; budget: number; groups: AdsPlanGroup[] };
export type AdsForecast = { c: string; budget: number; clicks: number; impr: number; cost: number; conv: number };
export type AdsRsa = { group: string; url: string; path: string[]; headlines: string[]; descriptions: string[] };

/** One card in Campaigns: a Google campaign or a Meta ad set, with what we track as label · text lines. */
export type AdsCard = { id: string; name: string; sub: string; platform: "Google Ads" | "Meta"; on: boolean; spend: number; leads: number; facts: { label: string; text: string }[] };

export type AdsCampaignsView = Page<{ google: number; meta: number; total: number; on: number; spent: number; results: number; planPrice: string }, AdsCard>;
export type AdsKeywordPlanView = Page<{ campaigns: number; groups: number; keywords: number; draftPages: number; forecastClicks: number; forecastCost: number; addPrice: string }, { kw: string; campaign: string; group: string; match: string; page: string }>;
export type AdsResultsView = Page<{
  cost: number; clicks: number; conv: number; impr: number;
  costChange: number; clicksChange: number; convChange: number; cpaChange: number;
  weeks: { label: string; cost: number; clicks: number; conv: number }[];
}, AdsCampaign>;
/** The Campaigns report panel (Google's columns) for 7, 30 or 90 days; `drill` is the opened campaign's detail. */
export type AdsReportView = Page<{
  range: string; rangeLabel: string; count: number; budget: number; impr: number; clicks: number; cost: number; conv: number;
  drill: { groups: AdsAdGroup[]; keywords: AdsKeyword[]; terms: AdsSearchTerm[] };
}, AdsCampaign>;
export type AdsGoogleCampaignThing = Page<{
  campaign: AdsCampaign; groups: AdsAdGroup[]; keywords: AdsKeyword[]; terms: AdsSearchTerm[]; ads: [string, string][];
  changes: { t: string; when: string }[]; goodTerms: number; badTerms: number;
}>;
export type AdsMetaSetThing = Page<{
  name: string; ads: AdsMetaAd[]; activeCount: number; daily: number; spend: number; leads: number; shareOfSpend: number;
  weeks: { w: string; spend: number; leads: number }[];
  sets: { s: string; ads: number; sp: number; l: number }[];
  changes: AdsChange[];
}>;
export type AdsMetaView = Page<{ spend: number; leads: number; cpl: number; target: number; adsCount: number; changesCount: number; ads: AdsMetaAd[]; changes: AdsChange[] }, AdsMetaWeek>;
export type AdsVariantsView = Page<{ rsa: AdsRsa; groups: string[] }>;
export type AdsPastPlansView = Page<{ count: number }, { name: string; when: string; sum: string; cost: string; st: string }>;
export type AdsPlannerView = Page<{
  toReview: number; goodFits: number; toCheck: number; inPlan: number; discarded: number; built: string; buildCost: string;
  ideas: AdsIdea[]; plan: AdsPlanCampaign[]; negatives: string[]; negativesTotal: number;
  organized: { campaigns: number; groups: number; keywords: number; negatives: number };
  forecast: AdsForecast[]; forecastTotal: { budget: number; clicks: number; cost: number; conv: number };
  loose: string[]; looseTotal: number;
  adGroups: { name: string; campaign: string; page: "live" | "draft" | "none" }[]; livePages: number; draftPages: number;
}>;

declare module "./shape" {
  interface ViewContracts {
    "ads.home": MediaHomeView;
    "ads.profile": MediaProfileView;
    "ads.campaigns": AdsCampaignsView;
    "ads.keywordPlan": AdsKeywordPlanView;
    "ads.results": AdsResultsView;
    "ads.report": AdsReportView;
    "ads.meta": AdsMetaView;
    "ads.variants": AdsVariantsView;
    "ads.pastPlans": AdsPastPlansView;
    "ads.planner": AdsPlannerView;
  }
  interface ThingContracts {
    "ads.campaign": AdsGoogleCampaignThing;
    "ads.metaSet": AdsMetaSetThing;
  }
  interface ListContracts {
    "ads.planKeywords": TablePage;
  }
  interface ActionContracts {
    "ads.tool.ideas": Action<Record<string, string>, TablePage>;
    "ads.tool.bids": Action<Record<string, string>, TablePage>;
    "ads.tool.volume": Action<Record<string, string>, TablePage>;
  }
}

export const adsContracts: AreaContracts = {
  area: "ads",
  views: {
    "ads.home": { summary: ["needs", "running", "waiting", "scheduled", "done", "total"], note: "Ads's Work rows and counts (agents list, Waiting on you, Work panel)" },
    "ads.profile": { summary: ["profile"], note: "Ads's profile card" },
    "ads.campaigns": { summary: ["google", "meta", "total", "on", "spent", "results", "planPrice"], note: "Ads › Campaigns: cards for Google campaigns and Meta ad sets" },
    "ads.keywordPlan": { summary: ["campaigns", "groups", "keywords", "draftPages", "forecastClicks", "forecastCost", "addPrice"], note: "Ads › Keyword plan" },
    "ads.results": { summary: ["cost", "clicks", "conv", "impr", "costChange", "clicksChange", "convChange", "cpaChange", "weeks"], note: "Ads › Results" },
    "ads.report": { summary: ["range", "rangeLabel", "count", "budget", "impr", "clicks", "cost", "conv", "drill"], note: "Campaigns panel (Google's columns), params: range 7|30|90", sample: { range: "30" } },
    "ads.meta": { summary: ["spend", "leads", "cpl", "target", "adsCount", "changesCount", "ads", "changes"], note: "Meta results panel" },
    "ads.variants": { summary: ["rsa", "groups"], note: "Ad variants (responsive search ads)" },
    "ads.pastPlans": { summary: ["count"], note: "Past keyword plans" },
    "ads.planner": { summary: ["toReview", "goodFits", "toCheck", "inPlan", "discarded", "built", "buildCost", "ideas", "plan", "negatives", "negativesTotal", "organized", "forecast", "forecastTotal", "loose", "looseTotal", "adGroups", "livePages", "draftPages"], note: "Keyword planner steps" },
  },
  things: {
    "ads.campaign": { summary: ["campaign", "groups", "keywords", "terms", "ads", "changes", "goodTerms", "badTerms"], note: "A Google Ads campaign's page (id c1…)", sample: "c2" },
    "ads.metaSet": { summary: ["name", "ads", "activeCount", "daily", "spend", "leads", "shareOfSpend", "weeks", "sets", "changes"], note: "A Meta ad set's page (id meta1…)", sample: "meta1" },
  },
  lists: {
    "ads.planKeywords": { summary: ["name", "noun", "total", "columns"], note: "Library › Keywords: the Google Ads plan" },
  },
  actions: {
    "ads.tool.ideas": { price: "Included", note: "Tool: keyword ideas (Google Keyword Planner)", sample: { seed: "contract management software" } },
    "ads.tool.bids": { price: "$0.30 a competitor", note: "Tool: competitor bids (SpyFu)", sample: { site: "ironclad.com" } },
    "ads.tool.volume": { price: "$0.002 a keyword", note: "Tool: search volume (DataForSEO)", sample: { kws: "clm software, clause library software" } },
  },
};
