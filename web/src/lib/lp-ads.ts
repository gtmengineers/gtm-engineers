// Ads → pages: each ad points at one version of a landing page, so the click lands on a page that says what
// the ad said. Pure (server, browser, tests).
//
// The tracked link for an ad = the page's address + ?v=<version id> (forces that version, still subject to the
// holdout so the lift stays measurable) + utm_source / utm_medium / utm_campaign / utm_content (the ad). The base
// gets no ?v. Ads come from three places: ABM LinkedIn campaigns (abm_li_campaigns), Creatives › approved ads, or a
// link added by hand for any ad platform. Which version each one goes to is kept on the page (page.ads).
import { resolve, type Audience, type PageVersion } from "./lp-versions";

export type AdPlatform = "linkedin" | "google" | "meta" | "x" | "reddit" | "other";
export const PLATFORMS: { id: AdPlatform; label: string; medium: string }[] = [
  { id: "linkedin", label: "LinkedIn", medium: "paid_social" }, { id: "google", label: "Google", medium: "cpc" }, { id: "meta", label: "Meta", medium: "paid_social" },
  { id: "x", label: "X", medium: "paid_social" }, { id: "reddit", label: "Reddit", medium: "paid_social" }, { id: "other", label: "Other", medium: "paid" },
];
export type PageAd = {
  id: string;
  /** Where the ad lives: an ABM LinkedIn campaign ("linkedin": abm_li_campaigns; "abm": an ABM campaign), an approved
   *  creative, or a link added by hand. Campaign ads aren't stored on the page: Ads → pages reads them from the campaign. */
  kind: "linkedin" | "abm" | "creative" | "link";
  /** The campaign id or creative id. */
  ref?: string;
  name: string; platform: AdPlatform;
  /** "base" or a version id. */
  versionId: string;
  /** utm_campaign (unique on the page) and utm_content. */
  campaign: string; content?: string;
  image?: string; headline?: string;
  /** Known numbers (LinkedIn syncs them; hand-added links may give them). */
  clicks?: number; impressions?: number;
  createdAt: string;
};

export const slug = (s: string) => s.replace(/\b1\s*:\s*1\b/g, "1to1").replace(/\b1\s*:\s*few\b/gi, "1tofew").toLowerCase().normalize("NFKD").replace(/[^\w\s-]/g, "").replace(/[\s_]+/g, "-").replace(/-+/g, "-").replace(/^-|-$/g, "").slice(0, 40) || "ad";
/** A utm_campaign not used by another ad on the page. */
export function freeCampaign(want: string, ads: Pick<PageAd, "id" | "campaign">[], self?: string): string {
  const base = slug(want); let c = base;
  for (let i = 2; ads.some((a) => a.id !== self && a.campaign === c); i++) c = `${base}-${i}`;
  return c;
}
/** The link to put in the ad. */
export function trackedLink(pageUrl: string, ad: Pick<PageAd, "platform" | "campaign" | "content" | "versionId">): string {
  let u: URL;
  try { u = new URL(pageUrl); } catch { return pageUrl; }
  if (ad.versionId && ad.versionId !== "base") u.searchParams.set("v", ad.versionId);
  const p = PLATFORMS.find((x) => x.id === ad.platform) ?? PLATFORMS[PLATFORMS.length - 1]!;
  u.searchParams.set("utm_source", p.id); u.searchParams.set("utm_medium", p.medium); u.searchParams.set("utm_campaign", ad.campaign);
  if (ad.content) u.searchParams.set("utm_content", ad.content);
  return u.toString();
}
/** What a tracked link carries, read back (the server reads the same params when serving). */
export function readLink(link: string): { version?: string; utm: { source?: string; campaign?: string } } {
  try { const s = new URL(link).searchParams; return { version: s.get("v") ?? undefined, utm: { source: s.get("utm_source") ?? undefined, campaign: s.get("utm_campaign") ?? undefined } }; }
  catch { return { utm: {} }; }
}
type PageLike = Parameters<typeof resolve>[0];
/** Which version a click on this link lands on for a visitor outside the holdout (what resolve() picks for it). */
export function landsOn(page: PageLike, link: string): string {
  const r = readLink(link);
  return resolve(page, { version: r.version, utm: r.utm }, { fill: false }).versionId;
}
/** Problems with an ad's link, in plain words (empty = it lands where it should). */
export function linkProblems(page: PageLike & { versions?: PageVersion[]; status?: string }, ad: PageAd, link: string): string[] {
  const out: string[] = [];
  if (page.status && page.status !== "live") out.push("Page isn't live yet");
  const v = (page.versions ?? []).find((x) => x.id === ad.versionId);
  if (ad.versionId !== "base" && !v) out.push("That version was deleted · goes to Base");
  else {
    const at = landsOn(page, link);
    const name = at === "base" ? "Base" : (page.versions ?? []).find((x) => x.id === at)?.name ?? "another version";
    if (v && v.status !== "ready") out.push(`Version is a draft · lands on ${name} until it's ready`);
    else if (at !== ad.versionId) out.push(`Lands on ${name}`);
  }
  return out;
}
/** An audience that catches this ad's clicks even without ?v (its utm_campaign). */
export const adAudience = (ad: Pick<PageAd, "campaign">): Audience => ({ match: "any", rules: [{ field: "utm_campaign", values: [ad.campaign] }] });
/** Does a version's own audience already catch this ad by its utm? */
export function utmCatches(v: Pick<PageVersion, "audience">, ad: Pick<PageAd, "platform" | "campaign">): boolean {
  const walk = (a: Audience): boolean => a.rules.some((r) => ("rules" in r ? walk(r) : (r.field === "utm_campaign" && (r.values ?? []).some((x) => x.toLowerCase() === ad.campaign)) || (r.field === "utm_source" && a.match === "any" && (r.values ?? []).some((x) => x.toLowerCase() === ad.platform))));
  return walk(v.audience);
}
export const ctrOf = (a: Pick<PageAd, "clicks" | "impressions">) => (a.impressions && a.impressions >= 100 && a.clicks != null ? a.clicks / a.impressions : null);

/** The sample page's ads (the walkthrough's three). Clicks cover the 30-day visitors lib/lp-results.ts demoRows
 * gives each version (its holdout included), so Ads → pages and Results agree. */
export function demoAds(at = "2026-11-13T00:00:00.000Z"): PageAd[] {
  return [
    { id: "ad_demo_mfg", kind: "link", name: "Your plants are leaking rebates", platform: "linkedin", versionId: "v_mfg", campaign: "mfg-playbook", headline: "Your plants are leaking rebates", clicks: 1_031, impressions: 54_260, createdAt: at },
    { id: "ad_demo_bank", kind: "link", name: "Audit-ready vendor contracts", platform: "linkedin", versionId: "v_bank", campaign: "bank-audit", headline: "Audit-ready vendor contracts", clicks: 689, impressions: 40_530, createdAt: at },
    { id: "ad_demo_base", kind: "link", name: "The 12 clauses that cost money", platform: "google", versionId: "base", campaign: "contract-risk", headline: "The 12 clauses that cost money", clicks: 742, impressions: 14_549, createdAt: at },
  ];
}

// ---- One landing link per ad (ABM ads ↔ pages) --------------------------------------------------------------------------------
// The campaign's own landing link is the one source of truth (abm_li_campaigns.landing_url, or an ABM campaign's
// li.ad.url). Ads → pages reads each campaign's link back (readLanding) to show which page and version it lands on, and
// "Send to this version" writes the campaign's link; nothing about a campaign is stored on the page, so the two can't disagree.

/** A page as the "Lands on" picker lists it (no sections: the preview loads the chosen page once). */
export type LandChoice = {
  id: string; name: string; status: "draft" | "live"; url: string;
  versions: { id: string; name: string; letter: string; color: string; status: "draft" | "ready"; industries: string[] }[];
};
/** Where a link lands, read back from the link. */
export type Landing =
  | { kind: "none" }
  | { kind: "page"; pageId: string; versionId: string; gone?: boolean }
  | { kind: "company"; pageId: string }
  | { kind: "url"; url: string };
/** What the picker (or Ads → pages) asks for. */
export type LandTarget = { pageId: string; versionId: string } | { url: string } | null;

const pathOf = (u: URL) => u.pathname.replace(/\/+$/, "") || "/";
/** Which page and version a landing link names (company link = ?a=, version = ?v=, else Base); any other address = "url". */
export function readLanding(url: string | null | undefined, pages: Pick<LandChoice, "id" | "url" | "versions">[]): Landing {
  const s = String(url ?? "").trim();
  if (!s) return { kind: "none" };
  let u: URL; try { u = new URL(s); } catch { return { kind: "url", url: s }; }
  for (const p of pages) {
    let pu: URL; try { pu = new URL(p.url); } catch { continue; }
    if (pu.host !== u.host || pathOf(pu) !== pathOf(u)) continue;
    if (u.searchParams.get("a")) return { kind: "company", pageId: p.id };
    const v = u.searchParams.get("v");
    if (!v) return { kind: "page", pageId: p.id, versionId: "base" };
    return p.versions.some((x) => x.id === v) ? { kind: "page", pageId: p.id, versionId: v } : { kind: "page", pageId: p.id, versionId: v, gone: true };
  }
  return { kind: "url", url: s };
}
/** Short amber warnings for a landing (empty = fine). */
export function landingWarnings(l: Landing, pages: Pick<LandChoice, "id" | "status" | "versions">[]): string[] {
  if (l.kind === "none") return ["No landing page"];
  if (l.kind === "url") return [];
  const p = pages.find((x) => x.id === l.pageId);
  if (!p) return ["That page was deleted"];
  const out: string[] = [];
  if (p.status !== "live") out.push("Page not published");
  if (l.kind === "page" && l.gone) out.push("That version was deleted");
  else if (l.kind === "page" && l.versionId !== "base" && p.versions.find((v) => v.id === l.versionId)?.status !== "ready") out.push("Lands on a draft");
  return out;
}
/** The industries a version's audience names (any depth). */
export function industriesOf(a: Audience | undefined): string[] {
  const out: string[] = [];
  const walk = (x: Audience) => { for (const r of x.rules ?? []) { if ("rules" in r) walk(r); else if (r.field === "industry") out.push(...(r.values ?? [])); } };
  if (a) walk(a);
  return [...new Set(out)];
}
/** The ready version whose audience is this industry (a 1:few cluster's default), else Base. */
export function versionForIndustry(p: Pick<LandChoice, "versions">, industry: string | null | undefined): string {
  const want = String(industry ?? "").trim().toLowerCase();
  if (!want) return "base";
  return p.versions.find((v) => v.status === "ready" && v.industries.some((i) => i.toLowerCase() === want))?.id ?? "base";
}
/** The link an ABM campaign uses: the page (+ ?v= or the company's ?a= token) + LinkedIn utm tags. */
export function campaignLink(pageUrl: string, versionId: string, c: { name: string; id: string }, token?: string): string {
  let url = pageUrl;
  if (versionId === "company" && token) { try { const u = new URL(pageUrl); u.searchParams.set("a", token); url = u.toString(); } catch { /* keep the page */ } }
  return trackedLink(url, { platform: "linkedin", campaign: slug(c.name), content: c.id, versionId: versionId === "company" ? "base" : versionId });
}
