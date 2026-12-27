// Competitor watching, demo data. Every competitor is a website; we read its site, its ads on Google, Meta,
// Instagram, LinkedIn and TikTok, its social accounts, its jobs and its news, and turn what changed into one-sentence
// facts. Deterministic per domain (hash, like lib/competitors.ts) and dated relative to "now", so the feed looks fresh.
import { nameOf } from "./competitors";
import { isLive } from "./mode";

export type Platform = "Google Ads" | "Meta" | "Instagram" | "LinkedIn" | "TikTok";
export const PLATFORMS: Platform[] = ["Google Ads", "Meta", "Instagram", "LinkedIn", "TikTok"];
/** Shown on hover wherever TikTok appears as a source or filter. */
export const TIKTOK_NOTE = "TikTok's ad library mostly covers ads shown in Europe";
export type Group = "website" | "ads" | "social" | "news";
export const GROUPS: [Group | "all", string][] = [["all", "All"], ["website", "Website"], ["ads", "Ads"], ["social", "Social"], ["news", "Hiring & news"]];
/** What a change is about: drives its icon, its button and whether Search shows it. */
export type Kind = "ads" | "adsStopped" | "longrun" | "pricing" | "home" | "page" | "content" | "post" | "followers" | "hiring" | "news";
export type Change = {
  id: string; domain: string; group: Group; kind: Kind; source: string; text: string; at: number; worth: boolean;
  /** Website changes: the text before and after. */ before?: string; after?: string;
  /** New pages: the path, and the search it targets (for "Add idea"). */ path?: string; keyword?: string;
};
export type Ad = { id: string; domain: string; platform: Platform; format: "Image" | "Video" | "Text"; headline: string; body: string; cta: string; landing: string; firstSeen: number; lastSeen: number; running: boolean; countries: string; versions: number };
export type Plan = { plan: string; now: string; was?: string; changed?: number };
export type WatchedPage = { name: string; path: string; changed: number; before: string; after: string };
export type NewPage = { path: string; type: "Blog" | "Product" | "Landing"; at: number; keyword: string };
export type Social = { platform: "LinkedIn" | "Instagram" | "TikTok" | "X"; handle: string; followers: number; delta: number; perWeek: number; top: string; failed?: boolean };
export type Job = { title: string; team: string; location: string; at: number };
export type News = { headline: string; outlet: string; at: number };
export type Watch = { pending?: boolean; domain: string; name: string; changes: Change[]; ads: Ad[]; pricing: Plan[]; pages: WatchedPage[]; newPages: NewPage[]; social: Social[]; jobs: Job[]; roles: number[]; news: News[]; sources: string[]; failed: string[] };

const hash = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; x = Math.imul(x ^ (x >>> 16), 0x45d9f3b) >>> 0; return (x ^ (x >>> 13)) >>> 0; };
const pick = <T,>(a: T[], n: number) => a[n % a.length]!;
const DAY = 86_400_000;
/** "n days ago at hh:mm", from now. */
const ago = (now: number, days: number, h: number) => { const d = new Date(now - days * DAY); d.setHours(7 + (h % 12), (h * 7) % 60, 0, 0); return Math.min(d.getTime(), now - 60_000 * (5 + (h % 50))); };

/** The competitor's own colors, for drawing ad placeholders (customer-side brand colors are fine in previews). */
const BRAND: Record<string, [string, string]> = { "ironclad.com": ["#1b1f3b", "#4f6bff"], "pandadoc.com": ["#0d3b2e", "#25a865"], "juro.com": ["#2d1458", "#8b5cf6"], "contractworks.com": ["#0b3a5b", "#1e88c8"], "spotdraft.com": ["#3b1306", "#f0592a"] };
export const brandOf = (d: string): [string, string] => BRAND[d] ?? [`hsl(${hash(d) % 360} 45% 22%)`, `hsl(${hash(d) % 360} 70% 52%)`];

const HEAD = ["Close contracts 3x faster", "AI contract review in minutes", "The contract platform legal loves", "Stop chasing signatures", "{n} for in-house legal", "Every contract, one place", "Redlines without the back-and-forth", "See {n} in 2 minutes", "Contract management, minus the chaos", "Your CLM, finally adopted"];
const BODY = ["Draft, negotiate and sign in one workspace. Trusted by 2,000+ teams.", "Spot risky clauses before they cost you. Free trial, no card.", "Templates, approvals and e-signature that sales actually uses.", "Get a renewal alert before every auto-renew. Book a demo.", "Move every contract out of email and into one searchable place."];
const CTA = ["Book a demo", "Start free trial", "Learn more", "Get started", "Watch video"];
const LAND = ["/demo", "/pricing", "/ai-contract-review", "/lp/clm-guide", "/free-trial", "/customers", "/lp/renewals"];
const NEW_PAGES: [string, NewPage["type"], string][] = [["/ai-contract-review", "Product", "ai contract review"], ["/blog/contract-renewal-checklist", "Blog", "contract renewal checklist"], ["/compare/docusign-alternative", "Landing", "docusign alternative"], ["/blog/what-is-clm", "Blog", "what is clm"], ["/solutions/sales-contracts", "Product", "sales contract software"], ["/blog/nda-template", "Blog", "nda template"], ["/lp/legal-ops-report", "Landing", "legal ops report"]];
const JOBS: [string, string][] = [["SDR", "Sales"], ["Account Executive", "Sales"], ["Product Marketing Manager", "Marketing"], ["Content Marketing Manager", "Marketing"], ["Senior Backend Engineer", "Engineering"], ["Solutions Engineer", "Sales"], ["Customer Success Manager", "Success"]];
const CITIES = ["Chicago", "New York", "Remote", "San Francisco", "Austin", "Boston"];
const OUTLETS = ["TechCrunch", "Business Insider", "Legal Tech News", "PR Newswire", "Forbes"];
// Each competitor's own posts: templated with its name so two companies never share a post.
const POSTS = ["Why {n} customers are moving off spreadsheets", "{n} just shipped AI redlining for every plan", "5 clauses that quietly cost you money, from the {n} team", "Behind the scenes at {n}'s 2026 customer summit", "How one {n} customer cut contract cycle time by 60%", "{n}'s new renewal dashboard, explained", "What {n} learned from 1,000 vendor contracts"];

export function watchOf(domain: string, now: number): Watch {
  // Live: nothing until the first real check has run; the page says "First check runs tonight".
  if (isLive()) return { domain, name: nameOf(domain), changes: [], ads: [], pricing: [], pages: [], newPages: [], social: [], jobs: [], roles: [], news: [], sources: [], failed: [], pending: true } as Watch;
  const h = hash(domain); const n = nameOf(domain); const id = (k: string) => `${domain}:${k}`;
  // Ads: a few per platform, some new this week, some long runners; TikTok only for some (its library is patchy).
  const ads: Ad[] = [];
  PLATFORMS.forEach((pl, pi) => {
    const count = pl === "TikTok" ? (h % 2 ? 0 : 2) : pl === "LinkedIn" ? 1 + (h % 3) : 2 + ((h >>> pi) % 3);
    for (let i = 0; i < count; i++) {
      const k = h + pi * 13 + i * 7; const first = pi < 3 && i <= (h >>> (pi + 3)) % 3 ? 1 + ((k + i) % 5) : 4 + ((k * 3) % 80);
      const stopped = i === 2 && pi === 0;
      ads.push({ id: id(`ad-${pi}-${i}`), domain, platform: pl, format: pl === "Google Ads" && i % 2 ? "Text" : pl === "TikTok" || (pl === "Meta" && i === 1) ? "Video" : "Image",
        headline: pick(HEAD, k).replace("{n}", n), body: pick(BODY, k >>> 2), cta: pick(CTA, k >>> 3), landing: domain + pick(LAND, k >>> 1),
        firstSeen: ago(now, first, k), lastSeen: stopped ? ago(now, 2, k) : now - 3_600_000 * (1 + (k % 5)), running: !stopped,
        countries: pl === "TikTok" ? "Germany, France, UK" : pick(["US, UK", "US", "US, Canada, UK", "Worldwide"], k), versions: 1 + (k % 4) });
    }
  });
  const newAds = ads.filter((a) => now - a.firstSeen < 7 * DAY);
  const base = [["Starter", 19 + (h % 3) * 10], ["Business", 39 + (h % 5) * 10], ["Enterprise", 0]] as const;
  const priced = h % 5 === 0 || (domain.includes("spotdraft")); // one competitor moved a price recently; never the same change twice
  const pricing: Plan[] = base.map(([plan, p], i) => ({ plan, now: p ? `$${i === 1 && priced ? p + 10 : p}` : "Custom", was: i === 1 && priced ? `$${p}` : undefined, changed: i === 1 && priced ? ago(now, 1 + (h % 4), h) : undefined }));
  const newPages: NewPage[] = [0, 1, 2].map((i) => { const [path, type, keyword] = pick(NEW_PAGES, h + i * 3); return { path, type, keyword, at: ago(now, 1 + (h % 5) + i * 9, h + i) }; });
  const pages: WatchedPage[] = [
    { name: "Home", path: "/", changed: ago(now, 2 + (h % 3), h), before: `Contract management for ${pick(["modern", "growing", "fast"], h)} teams`, after: `AI contract management for ${pick(["legal and sales", "every team", "in-house legal"], h >>> 2)}` },
    { name: "Pricing", path: "/pricing", changed: pricing[1]!.changed ?? ago(now, 20, h), before: priced ? `Business ${pricing[1]!.was}/user` : `Business ${pricing[1]!.now}/user, billed yearly`, after: priced ? `Business ${pricing[1]!.now}/user` : `Business ${pricing[1]!.now}/user, billed monthly or yearly` },
    { name: "Product", path: "/product", changed: ago(now, 9 + (h % 6), h), before: "Store, search and sign contracts", after: "Store, search, sign and review contracts with AI" },
    { name: "Customers", path: "/customers", changed: ago(now, 15 + (h % 9), h), before: "1,500+ customers", after: "2,000+ customers" },
  ];
  const linkFail = domain === "contractworks.com";
  const social: Social[] = (["LinkedIn", "Instagram", "TikTok", "X"] as const).map((platform, i) => ({ platform, handle: `@${n.toLowerCase()}`, followers: Math.round((h % 900 + 100) * [120, 18, 9, 25][i]!), delta: ((h >>> i) % 9) - 2, perWeek: [3 + (h % 4), 2, h % 3, 5][i]!, top: pick(POSTS, h + i).replace("{n}", n), failed: platform === "LinkedIn" && linkFail }));
  const jobs: Job[] = Array.from({ length: 3 + (h % 5) }, (_, i) => { const [title, team] = pick(JOBS, h + i * (i % 2 ? 1 : 3)); return { title, team, location: pick(CITIES, h + i), at: ago(now, (h % 6) + i * 3, h + i) }; });
  const roles = Array.from({ length: 12 }, (_, i) => 8 + ((h >>> (i % 8)) % 6) + Math.round(i * ((h % 3) / 2)));
  roles[11] = Math.max(roles[10]!, 8) + jobs.filter((j) => now - j.at < 7 * DAY).length;
  const news: News[] = [{ headline: pick([`${n} raises $${20 + (h % 80)}M Series ${pick(["B", "C", "D"], h)}`, `${n} launches AI contract review`, `${n} names new Chief Revenue Officer`, `${n} partners with Salesforce`], h >>> 5), outlet: pick(OUTLETS, h), at: ago(now, 3 + (h % 4), h) }, { headline: `${n} opens ${pick(CITIES, h >>> 3)} office`, outlet: pick(OUTLETS, h >>> 1), at: ago(now, 11, h) }];

  const changes: Change[] = [];
  const byPl = (pl: Platform) => newAds.filter((a) => a.platform === pl);
  for (const pl of PLATFORMS) { const a = byPl(pl); if (a.length) changes.push({ id: id(`new-${pl}`), domain, group: "ads", kind: "ads", source: pl, text: `${n} launched ${a.length} new ${pl === "Google Ads" ? "Google" : pl} ad${a.length > 1 ? "s" : ""}`, at: Math.max(...a.map((x) => x.firstSeen)), worth: a.length >= 3 && pl === "Meta" }); }
  const stopped = ads.filter((a) => !a.running); if (stopped.length && h % 3 === 0) changes.push({ id: id("stopped"), domain, group: "ads", kind: "adsStopped", source: stopped[0]!.platform, text: `${n} stopped ${stopped.length} ${stopped[0]!.platform === "Google Ads" ? "Google" : stopped[0]!.platform} ad${stopped.length > 1 ? "s" : ""}`, at: stopped[0]!.lastSeen, worth: false });
  const long = ads.find((a) => a.running && now - a.firstSeen > 60 * DAY); if (long && h % 2 === 0) changes.push({ id: id("long"), domain, group: "ads", kind: "longrun", source: long.platform, text: `${n}'s ${long.platform === "Google Ads" ? "Google" : long.platform} ad “${long.headline}” passed 60 days`, at: ago(now, 4 + (h % 3), h), worth: false });
  if (priced) changes.push({ id: id("price"), domain, group: "website", kind: "pricing", source: "Website", text: `Pricing: Business ${pricing[1]!.was} → ${pricing[1]!.now}`, at: pricing[1]!.changed!, worth: true, before: pages[1]!.before, after: pages[1]!.after, path: "/pricing" });
  if (h % 2 === 0) changes.push({ id: id("home"), domain, group: "website", kind: "home", source: "Website", text: `New home page headline: “${pages[0]!.after}”`, at: pages[0]!.changed, worth: false, before: pages[0]!.before, after: pages[0]!.after, path: "/" });
  newPages.forEach((p, i) => changes.push({ id: id(`page-${i}`), domain, group: "website", kind: "page", source: "Website", text: `New page: ${p.path}`, at: p.at, worth: p.type === "Product" && h % 2 === 1, path: p.path, keyword: p.keyword }));
  if (h % 2 === 1) changes.push({ id: id("content"), domain, group: "website", kind: "content", source: "Website", text: `Rewrote ${pick(["/blog/what-is-clm", "/contract-management", "/blog/contract-lifecycle"], h)}: 4 new sections`, at: ago(now, 5 + (h % 3), h + 9), worth: false, path: pick(["/blog/what-is-clm", "/contract-management", "/blog/contract-lifecycle"], h), keyword: pick(["what is clm", "contract management", "contract lifecycle management"], h) });
  social.filter((x) => !x.failed && x.perWeek).slice(0, 1).forEach((x, i) => changes.push({ id: id(`post-${i}`), domain, group: "social", kind: "post", source: x.platform, text: `${x.platform} post: “${x.top}”`, at: ago(now, i * 2 + 1, h + i), worth: false }));
  const fl = social.find((x) => x.delta >= 5); if (fl && h % 3 === 1) changes.push({ id: id("followers"), domain, group: "social", kind: "followers", source: fl.platform, text: `${n} gained ${fl.delta}% ${fl.platform} followers this month`, at: ago(now, 6, h), worth: false });
  const team = jobs.filter((j) => now - j.at < 8 * DAY); if (team.length && h % 4 !== 3) { const top = team[0]!; const same = team.filter((j) => j.team === top.team).length; changes.push({ id: id("jobs"), domain, group: "news", kind: "hiring", source: "Hiring", text: same >= 2 ? `${n} is hiring ${same} in ${top.team}` : `${n} is hiring a ${top.title}`, at: top.at, worth: same >= 3 }); }
  news.slice(0, 1).forEach((x, i) => changes.push({ id: id(`news-${i}`), domain, group: "news", kind: "news", source: "News", text: x.headline, at: x.at, worth: /raises/.test(x.headline) }));
  // About a week or two of changes per competitor; quieter competitors have fewer.
  changes.sort((a, b) => Number(b.worth) - Number(a.worth) || b.at - a.at); changes.splice(5 + (h % 4)); changes.sort((a, b) => b.at - a.at);
  return { domain, name: n, changes, ads, pricing, pages, newPages, social, jobs, roles, news, sources: ["Website", ...PLATFORMS.filter((p) => ads.some((a) => a.platform === p)), "Social", "Hiring & news"], failed: linkFail ? ["LinkedIn"] : [] };
}

/** The first check after adding a competitor, one source at a time (demo: ~2 s each). */
export const WATCH_STEPS = ["Website", "Google Ads", "Meta", "LinkedIn", "TikTok", "Social", "Hiring & news"] as const;
export const watchStep = (at: number, now: number) => Math.min(WATCH_STEPS.length, Math.floor((now - at) / 2000));

/** Search-relevant changes (new pages, pricing, content): what the Search agent shows. */
export const forSearch = (c: Change) => c.group === "website";
/** The one button per change: what it says and where it goes. */
export function actionOf(c: Change): { label: string; href?: string; out?: boolean; idea?: string } {
  switch (c.kind) {
    case "ads": case "adsStopped": case "longrun": return { label: "See ads", href: `/competitors/${c.domain}?tab=ads` };
    case "pricing": case "home": return { label: "Compare", href: `/competitors/${c.domain}?tab=changes` };
    case "page": case "content": return { label: "Add idea", idea: c.keyword };
    case "hiring": return { label: "See roles", href: `/competitors/${c.domain}?tab=changes` };
    default: return { label: "Open page", href: c.kind === "post" || c.kind === "followers" ? `/competitors/${c.domain}?tab=linkedin` : `https://${c.domain}`, out: c.kind === "news" };
  }
}
export const DAYMS = DAY;
/** "Today", "Yesterday", "Mon, Oct 26". */
export function dayLabel(at: number, now: number) {
  const d = new Date(at), t = new Date(now); const sd = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((sd(t) - sd(d)) / DAY);
  return diff === 0 ? "Today" : diff === 1 ? "Yesterday" : d.toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });
}
export const timeAgo = (at: number, now: number) => { const m = Math.max(1, Math.round((now - at) / 60000)); return m < 60 ? `${m}m ago` : m < 1440 ? `${Math.round(m / 60)}h ago` : `${Math.round(m / 1440)}d ago`; };
export const shortDate = (at: number) => new Date(at).toLocaleDateString("en-US", { day: "numeric", month: "short" });
export const daysRunning = (a: Ad) => Math.max(1, Math.round((a.lastSeen - a.firstSeen) / DAY));
