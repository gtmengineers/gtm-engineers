// Ads: the audience estimate, ads per account (1:1 campaigns, 1:few clusters) and results per account.
import { uid } from "../uid";
import { accOf, offering, reachable } from "./helpers";
import type { AbmState, Account, Campaign } from "./types";
import { MAX_COMPANIES, MIN_AUDIENCE } from "./types";

// ---- ads -----------------------------------------------------------------------------------------------------------
/** LinkedIn members the campaign reaches (demo estimate from company size, titles and seniority; live asks LinkedIn). */
export function audience(p: AbmState, c: Pick<Campaign, "companies" | "titles" | "seniority">): number {
  const share = Math.min(0.9, 0.15 * c.titles.length + 0.1 * c.seniority.length);
  return Math.round(c.companies.reduce((sum, id) => sum + (accOf(p, id)?.employees ?? 0) * share, 0));
}

// ---- ads per account ----------------------------------------------------------------------------------------------
export const CLUSTER_MIN = 8, CLUSTER_MAX = 30;
const DEFAULT_SENIORITY = ["Director", "VP", "CXO"];
const DEFAULT_TITLES = ["Head of Operations", "COO", "General Counsel", "Legal Operations Lead"];
/** The tier campaign whose people targeting the reach check borrows. */
const tierCampaign = (p: AbmState, tier: number) => p.campaigns.find((c) => (c.kind ?? "tier") === "tier" && c.tier === tier && c.titles.length);
/** The committee's titles at this account (people in a buying role), else the tier campaign's. */
export const committeeTitles = (p: AbmState, a: Account) => { const t = [...new Set(reachable(p, a.id).filter((x) => x.role).map((x) => x.title).filter(Boolean))].slice(0, 5); return t.length ? t : tierCampaign(p, a.tier ?? 3)?.titles ?? DEFAULT_TITLES; };
/** This account's reach on LinkedIn for the committee targeting (LinkedIn's Audience Counts live; an estimate here). */
export function accountReach(p: AbmState, a: Account): number {
  const t = tierCampaign(p, a.tier ?? 3);
  return audience(p, { companies: [a.id], titles: t?.titles ?? DEFAULT_TITLES, seniority: t?.seniority ?? DEFAULT_SENIORITY });
}
export const clusterOf = (a: Pick<Account, "tier" | "industry">) => `Tier ${a.tier ?? 3} · ${a.industry || "Other"}`;
/** The draft campaign for a cluster (one per cluster; a live one takes a new campaign). */
export const clusterCampaign = (p: AbmState, label: string) => p.campaigns.find((c) => c.kind === "cluster" && c.cluster === label && c.state !== "live" && c.state !== "paused")
  ?? p.campaigns.find((c) => c.kind === "cluster" && c.cluster === label);
export const oneCampaign = (p: AbmState, accountId: string) => p.campaigns.find((c) => c.kind === "one" && c.companies[0] === accountId);
/** Results for one account across campaigns: spend is the campaign's spend by its share of impressions. */
export function accountResults(p: AbmState, accountId: string) {
  let spend = 0, impressions = 0, clicks = 0;
  for (const c of p.campaigns) {
    const r = c.results.find((x) => x.accountId === accountId); if (!r) continue;
    const all = c.results.reduce((s, x) => s + x.impressions, 0);
    spend += all ? (c.spend * r.impressions) / all : 0; impressions += r.impressions; clicks += r.clicks;
  }
  const engagedPeople = new Set(p.signals.filter((x) => x.accountId === accountId && x.kind === "ad" && x.personId).map((x) => x.personId)).size;
  return { spend: Math.round(spend), impressions, clicks, engagedPeople };
}

export function startOne(p: AbmState, a: Account): Campaign {
  const cur = oneCampaign(p, a.id); if (cur) return cur;
  const t = tierCampaign(p, a.tier ?? 3);
  // The reach check's targeting (the tier's titles and seniority) plus the committee's own titles: never narrower than the check.
  const titles = [...new Set([...(t?.titles ?? DEFAULT_TITLES), ...committeeTitles(p, a)])].slice(0, 8);
  const c: Campaign = { id: uid(), kind: "one", tier: a.tier ?? 1, name: `1:1 · ${a.name}`, companies: [a.id], titles, seniority: t?.seniority ?? DEFAULT_SENIORITY,
    creative: { kind: "headline", accountId: a.id, label: `${a.name}: ${offering().toLowerCase()} without the busywork` }, daily: 20, cap: 600, state: "draft", results: [], spend: 0 };
  p.campaigns.push(c);
  return c;
}
export function addCluster(p: AbmState, accs: Account[]): Campaign[] {
  const out: Campaign[] = [];
  for (const label of [...new Set(accs.map(clusterOf))]) {
    const ids = accs.filter((a) => clusterOf(a) === label).map((a) => a.id);
    let c = clusterCampaign(p, label);
    if (c && (c.state === "live" || c.state === "paused")) c = undefined;
    if (!c) {
      const a0 = accs.find((a) => clusterOf(a) === label)!; const t = tierCampaign(p, a0.tier ?? 3);
      const n = p.campaigns.filter((x) => x.kind === "cluster" && x.cluster === label).length;
      c = { id: uid(), kind: "cluster", cluster: label, tier: a0.tier ?? 3, name: n ? `${label} · ${n + 1}` : label, companies: [], titles: t?.titles ?? DEFAULT_TITLES, seniority: t?.seniority ?? DEFAULT_SENIORITY,
        creative: { kind: "headline", label: `${offering()} for ${String(a0.industry || "your").toLowerCase()} teams` }, daily: 30, cap: 900, state: "draft", results: [], spend: 0 };
      p.campaigns.push(c);
    }
    c.companies = [...new Set([...c.companies, ...ids])].slice(0, MAX_COMPANIES);
    if (c.state === "approved") c.state = "draft";
    out.push(c);
  }
  return out;
}
export function adsForAccount(p: AbmState, a: Account): { id: string; note: string } {
  if (accountReach(p, a) >= MIN_AUDIENCE) { const c = startOne(p, a); return { id: c.id, note: `Draft 1:1 campaign “${c.name}” · approve it in Ads` }; }
  const [c] = addCluster(p, [a]);
  return { id: c!.id, note: `In the cluster “${c!.name}” (${c!.companies.length} companies) · approve it in Ads` };
}
