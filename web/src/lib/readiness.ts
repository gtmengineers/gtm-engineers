// AI readiness: can AI search and agents find and read the site? Pure graders and drafts, shared by the server check
// (pipeline/search/readiness.ts, which fetches the public files) and the demo (no network).
//
// Bot names are the vendors' own robots.txt tokens (read 13 Nov 2026):
//   OpenAI      developers.openai.com/api/docs/bots: OAI-SearchBot (ChatGPT search), ChatGPT-User (a person's request;
//               "robots.txt rules may not apply"), GPTBot (training).
//   Anthropic   support.claude.com/en/articles/8896518: Claude-SearchBot (search), Claude-User (a person's request),
//               ClaudeBot (training). Each obeys its own rules; blocking one doesn't block the others.
//   Perplexity  docs.perplexity.ai/guides/bots: PerplexityBot (search index), Perplexity-User (a person's request).
//   Google      developers.google.com/search/docs/crawling-indexing/google-common-crawlers: Googlebot (Search, AI
//               Overviews); Google-Extended is a control token for Gemini training and grounding, "does not impact a
//               site's inclusion in Google Search nor is it used as a ranking signal".
//   Microsoft   Bingbot (Bing, and Copilot answers built on Bing).
//   Apple       support.apple.com/en-us/119829: Applebot (Siri, Spotlight), Applebot-Extended (training control).
//   Others      CCBot (Common Crawl, feeds many models), Bytespider (ByteDance), meta-externalagent (Meta AI training).

/** "unknown": we couldn't check it (the pages or robots.txt didn't load). Shown as "Couldn't check", never a pass. */
export type Status = "pass" | "fix" | "warn" | "info" | "unknown";
export type FixKind = "robots" | "llms" | "jsonld";
export type Item = { id: string; group: Group; label: string; status: Status; detail: string; why: string; fix?: FixKind };
export type Group = "AI crawlers" | "Readable without JavaScript" | "Structured data" | "Sitemap and llms.txt" | "Basics";
export const GROUP_ORDER: Group[] = ["AI crawlers", "Readable without JavaScript", "Structured data", "Sitemap and llms.txt", "Basics"];

export type Bot = { token: string; owner: string; kind: "search" | "user" | "training"; what: string };
export const BOTS: Bot[] = [
  { token: "OAI-SearchBot", owner: "OpenAI", kind: "search", what: "ChatGPT search results" },
  { token: "ChatGPT-User", owner: "OpenAI", kind: "user", what: "Pages ChatGPT opens when someone asks" },
  { token: "Claude-SearchBot", owner: "Anthropic", kind: "search", what: "Claude's search results" },
  { token: "Claude-User", owner: "Anthropic", kind: "user", what: "Pages Claude opens when someone asks" },
  { token: "PerplexityBot", owner: "Perplexity", kind: "search", what: "Perplexity answers" },
  { token: "Perplexity-User", owner: "Perplexity", kind: "user", what: "Pages Perplexity opens when someone asks" },
  { token: "Googlebot", owner: "Google", kind: "search", what: "Google Search and AI Overviews" },
  { token: "Bingbot", owner: "Microsoft", kind: "search", what: "Bing and Copilot answers" },
  { token: "Applebot", owner: "Apple", kind: "search", what: "Siri and Spotlight" },
  { token: "GPTBot", owner: "OpenAI", kind: "training", what: "Training OpenAI's models" },
  { token: "ClaudeBot", owner: "Anthropic", kind: "training", what: "Training Claude" },
  { token: "Google-Extended", owner: "Google", kind: "training", what: "Gemini training and grounding (not Search ranking)" },
  { token: "Applebot-Extended", owner: "Apple", kind: "training", what: "Training Apple's models" },
  { token: "CCBot", owner: "Common Crawl", kind: "training", what: "Common Crawl, used to train many models" },
  { token: "Bytespider", owner: "ByteDance", kind: "training", what: "Training ByteDance's models" },
  { token: "meta-externalagent", owner: "Meta", kind: "training", what: "Training Meta AI" },
];

// ---- robots.txt (RFC 9309) -------------------------------------------------------------------------------------------
type Rule = { allow: boolean; path: string };
type RGroup = { agents: string[]; rules: Rule[] };
export function parseRobots(text: string): RGroup[] {
  const groups: RGroup[] = []; let cur: RGroup | null = null; let lastWasAgent = false;
  for (const raw of String(text ?? "").split(/\r?\n/)) {
    const line = raw.replace(/#.*$/, "").trim(); if (!line) continue;
    const m = line.match(/^([A-Za-z-]+)\s*:\s*(.*)$/); if (!m) continue;
    const key = m[1]!.toLowerCase(); const val = m[2]!.trim();
    if (key === "user-agent") {
      if (!cur || !lastWasAgent) { cur = { agents: [], rules: [] }; groups.push(cur); }
      cur.agents.push(val.toLowerCase()); lastWasAgent = true; continue;
    }
    lastWasAgent = false;
    if (!cur) continue;
    if (key === "allow" || key === "disallow") { if (key === "disallow" && !val) continue; cur.rules.push({ allow: key === "allow", path: val }); }
  }
  return groups;
}
const toRe = (p: string) => {
  const end = p.endsWith("$");
  const body = (end ? p.slice(0, -1) : p).split("*").map((s) => s.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*");
  return new RegExp(`^${body}${end ? "$" : ""}`);
};
/** Is `path` allowed for `bot`? The most specific group (exact token, else `*`), then the longest matching rule; Allow
 *  wins a tie. Groups naming the same bot are merged, as the RFC says. */
export function allowed(groups: RGroup[], bot: string, path = "/"): boolean {
  const b = bot.toLowerCase();
  let mine = groups.filter((g) => g.agents.includes(b));
  if (!mine.length) mine = groups.filter((g) => g.agents.includes("*"));
  const rules = mine.flatMap((g) => g.rules);
  let best: Rule | null = null;
  for (const r of rules) {
    let re: RegExp; try { re = toRe(r.path); } catch { continue; }
    if (!re.test(path)) continue;
    const len = r.path.replace(/\*/g, "").length;
    const bl = best ? best.path.replace(/\*/g, "").length : -1;
    if (len > bl || (len === bl && r.allow && !best!.allow)) best = r;
  }
  return best ? best.allow : true;
}
export const robotsSitemapLines = (text: string) => [...String(text ?? "").matchAll(/^\s*sitemap\s*:\s*(\S+)/gim)].map((m) => m[1]!);

// ---- HTML ------------------------------------------------------------------------------------------------------------
const ent = (s: string) => s.replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;|&apos;/g, "'").replace(/&#(\d+);/g, (_, n) => String.fromCharCode(Number(n)));
/** The words a reader sees without running JavaScript: scripts, styles, templates and hidden bits left out. */
export function visibleText(html: string): string {
  const body = String(html ?? "").replace(/<!--[\s\S]*?-->/g, " ").replace(/<(script|style|noscript|template|svg|iframe|head)\b[\s\S]*?<\/\1>/gi, " ");
  return ent(body.replace(/<[^>]+>/g, " ")).replace(/\s+/g, " ").trim();
}
export const wordCount = (t: string) => (t.match(/[\p{L}\p{N}][\p{L}\p{N}'’-]*/gu) ?? []).length;
const attr = (tag: string, name: string) => tag.match(new RegExp(`\\b${name}\\s*=\\s*("([^"]*)"|'([^']*)'|([^\\s>]+))`, "i"))?.slice(2).find((x) => x !== undefined);
const metaTags = (html: string) => [...String(html ?? "").matchAll(/<meta\b[^>]*>/gi)].map((m) => m[0]);
export function meta(html: string, key: string): string | null {
  for (const t of metaTags(html)) { const k = (attr(t, "name") ?? attr(t, "property") ?? "").toLowerCase(); if (k === key.toLowerCase()) return ent(attr(t, "content") ?? "").trim() || null; }
  return null;
}
export const titleOf = (html: string) => { const m = String(html ?? "").match(/<title\b[^>]*>([\s\S]*?)<\/title>/i); return m ? ent(m[1]!).replace(/\s+/g, " ").trim() : null; };
export const canonicalOf = (html: string) => { for (const m of String(html ?? "").matchAll(/<link\b[^>]*>/gi)) if (/\brel\s*=\s*["']?canonical/i.test(m[0])) return attr(m[0], "href") ?? null; return null; };
export const langOf = (html: string) => String(html ?? "").match(/<html\b[^>]*\blang\s*=\s*["']?([\w-]+)/i)?.[1] ?? null;

/** Every schema.org type in the page's JSON-LD (inside @graph too), and blocks that don't parse. */
export function jsonLdTypes(html: string): { types: string[]; broken: number; sameAs: string[] } {
  const types = new Set<string>(); const sameAs = new Set<string>(); let broken = 0;
  const walk = (v: any, depth = 0) => {
    if (!v || typeof v !== "object" || depth > 6) return;
    if (Array.isArray(v)) { v.forEach((x) => walk(x, depth + 1)); return; }
    const t = v["@type"]; (Array.isArray(t) ? t : t ? [t] : []).forEach((x: unknown) => types.add(String(x)));
    const sa = v.sameAs; (Array.isArray(sa) ? sa : sa ? [sa] : []).forEach((x: unknown) => typeof x === "string" && sameAs.add(x));
    for (const k of Object.keys(v)) if (k !== "@type" && typeof v[k] === "object") walk(v[k], depth + 1);
  };
  for (const m of String(html ?? "").matchAll(/<script\b[^>]*type\s*=\s*["']?application\/ld\+json["']?[^>]*>([\s\S]*?)<\/script>/gi)) {
    try { walk(JSON.parse(m[1]!.trim().replace(/^<!\[CDATA\[|\]\]>$/g, ""))); } catch { broken++; }
  }
  return { types: [...types], broken, sameAs: [...sameAs] };
}
/** Profile links on the page (LinkedIn, X, YouTube, GitHub, Crunchbase…), for Organization.sameAs. */
export function profileLinks(html: string): string[] {
  const out = new Set<string>();
  for (const m of String(html ?? "").matchAll(/href\s*=\s*["'](https?:\/\/(?:www\.)?(?:linkedin\.com\/company|x\.com|twitter\.com|youtube\.com|github\.com|crunchbase\.com\/organization|facebook\.com|instagram\.com|g2\.com\/products)\/[^"'#?\s]+)["']/gi)) out.add(m[1]!.replace(/\/+$/, ""));
  return [...out].slice(0, 8);
}

// ---- llms.txt (llmstxt.org) ------------------------------------------------------------------------------------------
export type LlmsGrade = { ok: boolean; h1: string | null; summary: boolean; sections: number; links: number; offSite: number; problems: string[] };
export function gradeLlms(text: string, host: string): LlmsGrade {
  const t = String(text ?? "").replace(/^﻿/, "");
  const problems: string[] = [];
  if (/^\s*<(!doctype|html)/i.test(t)) return { ok: false, h1: null, summary: false, sections: 0, links: 0, offSite: 0, problems: ["It's a web page, not a text file"] };
  const lines = t.split(/\r?\n/); const first = lines.find((l) => l.trim());
  const h1 = first && /^#\s+\S/.test(first) ? first.replace(/^#\s+/, "").trim() : null;
  if (!h1) problems.push("Doesn't start with a # title");
  const summary = lines.some((l) => /^>\s*\S/.test(l));
  if (!summary) problems.push("No > summary line");
  const sections = lines.filter((l) => /^##\s+\S/.test(l)).length;
  const links = [...t.matchAll(/\[[^\]]+\]\((https?:\/\/[^)\s]+|\/[^)\s]*)\)/g)].map((m) => m[1]!);
  const bare = (u: string) => { try { return new URL(u).hostname.replace(/^www\./, ""); } catch { return host; } };
  const offSite = links.filter((u) => /^https?:/.test(u) && bare(u) !== host.replace(/^www\./, "")).length;
  if (!sections) problems.push("No ## sections of links");
  if (!links.length) problems.push("No links to your pages");
  return { ok: !!h1 && links.length > 0, h1, summary, sections, links: links.length, offSite, problems };
}

// ---- the result ------------------------------------------------------------------------------------------------------
export type PageRead = { url: string; status: number; words: number; title: string | null; description: string | null; types: string[]; canonical: string | null; /** ms to the last byte of HTML, and to the first byte (final address, after redirects) */ ms?: number; ttfb?: number; kb?: number; noindex?: boolean };
export type Raw = {
  site: string;                 // bare host
  home: string | null;          // final address of the home page
  hosts: { from: string; to: string | null; status: number; hops: number }[];   // https://x, https://www.x, http://x
  robots: { status: number; text: string } | null;
  llms: { status: number; text: string } | null;
  llmsFull: { status: number; bytes: number } | null;
  sitemap: { pages: number; files: number; inRobots: boolean; fromBing?: number; /** the first 200 addresses, for the llms.txt draft */ list?: string[] };
  pages: PageRead[];            // home first, then a few key pages
  homeHtml?: { ogTitle: string | null; ogImage: string | null; ogDescription: string | null; twitterCard: string | null; lang: string | null; sameAs: string[]; profiles: string[]; xRobots?: string | null };
  firewall: { bot: string; status: number }[];   // the home page asked for as a few AI bots
};
export type BotRow = Bot & { allowed: boolean };
export type Readiness = { site: string; at: string; items: Item[]; pass: number; total: number; bots: BotRow[]; raw: Raw };

const WHY = {
  bots: "AI search tools only quote pages their crawler may read. Blocking OAI-SearchBot, Claude-SearchBot or PerplexityBot keeps you out of ChatGPT, Claude and Perplexity answers.",
  training: "Training crawlers don't decide whether AI search quotes you today. Blocking them is a policy choice; it doesn't hurt search.",
  firewall: "Some CDNs and firewalls (Cloudflare's 'Block AI bots' for one) turn AI crawlers away before robots.txt is read. We asked for your home page as a few AI bots.",
  render: "AI crawlers mostly read the raw HTML and don't run JavaScript. A page that fills in only after scripts run looks empty to them.",
  org: "Organization markup tells AI tools and Google your name, logo, website and profiles, so answers describe the right company.",
  product: "Product or Service markup says what you sell in a form machines read without guessing.",
  faq: "Question-and-answer markup and Article markup help AI tools lift exact answers, authors and dates.",
  sitemap: "A sitemap lists every page so crawlers (and our content audit) find the ones no link points to.",
  llms: "llms.txt is a short Markdown map of your best pages for AI agents (llmstxt.org). Google says it doesn't use it; some agents and IDE tools do. Cheap to add.",
  canonical: "www and non-www should be one site: one redirects to the other with a permanent redirect, so links and rankings aren't split.",
  https: "Plain http should redirect to https.",
  meta: "Title, description and Open Graph tags are what AI tools and link previews show for your pages.",
  speed: "Crawlers give up on slow or very heavy pages. One load of your home page from our server: time to the first byte, then to the whole HTML.",
  noindex: "A noindex tag tells every search engine, and the AI tools built on them, to leave the page out.",
};

/** Milliseconds as seconds people can read: 0.04 s, 0.35 s, 1.2 s (never "0.0 s"). */
export const secs = (ms: number) => { const s = Math.max(0, ms) / 1000; return `${s >= 1 ? s.toFixed(1) : s >= 0.01 ? s.toFixed(2) : "under 0.01"} s`; };
const plural = (n: number, w: string, many = `${w}s`) => `${n} ${n === 1 ? w : many}`;
const pathOf = (u: string) => { try { return new URL(u).pathname || "/"; } catch { return "/"; } };

/** Grade what was read. Pure: the same input always gives the same checklist. */
export function grade(raw: Raw, at = new Date().toISOString()): Readiness {
  const items: Item[] = [];
  const add = (i: Item) => items.push(i);
  const groups = raw.robots && raw.robots.status === 200 ? parseRobots(raw.robots.text) : [];
  const keyPaths = [...new Set(["/", ...raw.pages.map((p) => pathOf(p.url))])];

  // AI crawlers
  const blockedOn = (b: Bot) => keyPaths.filter((p) => !allowed(groups, b.token, p));
  const search = BOTS.filter((b) => b.kind !== "training");
  const blocked = search.filter((b) => blockedOn(b).length);
  // Nothing loaded (no page, or robots.txt neither read nor clearly missing): we can't say the bots get in.
  const read = raw.pages.filter((p) => p.status === 200);
  const robotsKnown = raw.robots?.status === 200 || raw.robots?.status === 404 || raw.robots?.status === 410;
  const botsUnknown = !blocked.length && (!read.length || !robotsKnown);
  add({ id: "bots-search", group: "AI crawlers", label: "ChatGPT, Perplexity and Google's AI can read your site", status: blocked.length ? "fix" : botsUnknown ? "unknown" : "pass",
    detail: blocked.length ? `Blocked: ${blocked.map((b) => b.token).join(", ")}` : botsUnknown ? (!read.length ? "Couldn't read your site" : "Couldn't load robots.txt") : raw.robots?.status === 200 ? `${search.length} search and assistant bots allowed` : "No robots.txt file, so every bot is allowed",
    why: WHY.bots, fix: blocked.length ? "robots" : undefined });
  const train = BOTS.filter((b) => b.kind === "training");
  const tBlocked = train.filter((b) => blockedOn(b).length);
  add({ id: "bots-training", group: "AI crawlers", label: "AI training · your choice", status: "info",
    detail: tBlocked.length ? `Blocked: ${tBlocked.map((b) => b.token).join(", ")} · your choice` : "All allowed · your choice", why: WHY.training });
  const walls = raw.firewall.filter((f) => f.status === 401 || f.status === 403 || f.status === 429 || f.status === 503);
  if (raw.firewall.length) add({ id: "firewall", group: "AI crawlers", label: "Your site lets AI assistants in", status: walls.length ? "warn" : "pass",
    detail: walls.length ? `Turned away as ${walls.map((w) => `${w.bot} (${w.status})`).join(", ")} · check your CDN's AI bot setting` : `Home page loads for ${raw.firewall.map((f) => f.bot).join(", ")}`, why: WHY.firewall });

  // Readable without JavaScript
  const thin = read.filter((p) => p.words < 150);
  add({ id: "render", group: "Readable without JavaScript", label: "Pages show their text without JavaScript", status: !read.length ? "unknown" : thin.length ? (thin.length === read.length ? "fix" : "warn") : "pass",
    detail: !read.length ? "Couldn't read your pages" : thin.length ? `${thin.map((p) => `${pathOf(p.url)} (${p.words} words)`).slice(0, 3).join(", ")} look${thin.length === 1 ? "s" : ""} empty without scripts` : `${plural(read.length, "page")} checked · ${Math.round(read.reduce((n, p) => n + p.words, 0) / read.length)} words each on average`,
    why: WHY.render });
  const noindex = read.filter((p) => p.noindex);
  if (noindex.length || raw.homeHtml?.xRobots) add({ id: "noindex", group: "Readable without JavaScript", label: "Pages aren't hidden from search", status: noindex.length ? "fix" : "pass",
    detail: noindex.length ? `noindex on ${noindex.map((p) => pathOf(p.url)).join(", ")}` : "No noindex", why: WHY.noindex });

  // Structured data
  const types = new Set(raw.pages.flatMap((p) => p.types));
  const has = (...t: string[]) => t.some((x) => types.has(x));
  const org = has("Organization", "Corporation", "OnlineBusiness", "LocalBusiness", "ProfessionalService", "NGO", "EducationalOrganization");
  const NOPAGE = "Couldn't read your pages";
  add({ id: "jsonld-org", group: "Structured data", label: "Your company details, for AI and Google", status: org ? "pass" : !read.length ? "unknown" : "fix", detail: org ? "Found" : !read.length ? NOPAGE : "Missing on the pages we checked", why: WHY.org, fix: org || !read.length ? undefined : "jsonld" });
  const prod = has("Product", "Service", "SoftwareApplication", "WebApplication", "Offer");
  add({ id: "jsonld-product", group: "Structured data", label: "What you sell, in a form AI reads", status: prod ? "pass" : !read.length ? "unknown" : "fix", detail: prod ? [...types].filter((t) => ["Product", "Service", "SoftwareApplication", "WebApplication", "Offer"].includes(t)).join(", ") : !read.length ? NOPAGE : "Missing", why: WHY.product, fix: prod || !read.length ? undefined : "jsonld" });
  const faq = has("FAQPage", "Article", "BlogPosting", "NewsArticle", "HowTo", "QAPage");
  add({ id: "jsonld-content", group: "Structured data", label: "Answers AI can quote", status: faq ? "pass" : !read.length ? "unknown" : "warn", detail: faq ? [...types].filter((t) => ["FAQPage", "Article", "BlogPosting", "NewsArticle", "HowTo", "QAPage"].includes(t)).join(", ") : !read.length ? NOPAGE : "None on the pages we checked", why: WHY.faq });

  // Sitemap and llms.txt
  add({ id: "sitemap", group: "Sitemap and llms.txt", label: "Sitemap", status: raw.sitemap.pages ? (raw.sitemap.inRobots ? "pass" : "warn") : "fix",
    detail: raw.sitemap.pages ? `${plural(raw.sitemap.pages, "page")}${raw.sitemap.fromBing ? ` · ${raw.sitemap.fromBing} more from Bing` : ""}${raw.sitemap.inRobots ? "" : " · not listed in robots.txt"}` : "None found",
    why: WHY.sitemap, fix: raw.sitemap.pages && !raw.sitemap.inRobots ? "robots" : undefined });
  const lg = raw.llms?.status === 200 ? gradeLlms(raw.llms.text, raw.site) : null;
  add({ id: "llms", group: "Sitemap and llms.txt", label: "A guide for AI (llms.txt)", status: !lg ? "fix" : lg.ok && lg.summary ? "pass" : "warn",
    detail: !lg ? "Missing" : lg.ok && lg.summary ? `${plural(lg.links, "link")} in ${plural(lg.sections, "section")}${raw.llmsFull?.status === 200 ? " · llms-full.txt too" : ""}` : lg.problems.join(" · "),
    why: WHY.llms, fix: !lg || !(lg.ok && lg.summary) ? "llms" : undefined });

  // Basics
  const finals = raw.hosts.filter((h) => h.from.startsWith("https://")).map((h) => h.to);
  const okFinals = finals.filter(Boolean) as string[];
  const oneHost = okFinals.length >= 1 && new Set(okFinals.map((u) => { try { return new URL(u).host; } catch { return u; } })).size === 1;
  const split = okFinals.length === 2 && !oneHost;
  const pretty = (u: string | null) => (u ?? "").replace(/^https?:\/\//, "").replace(/\/$/, "");
  const wwwHop = raw.hosts.find((h) => h.from.startsWith("https://") && h.to && h.hops > 0);
  add({ id: "canonical-host", group: "Basics", label: "One address: www or not", status: split ? "fix" : !okFinals.length ? "fix" : "pass",
    detail: split ? `${pretty(raw.hosts[0]?.from ?? "")} and ${pretty(raw.hosts[1]?.from ?? "")} both load without a redirect` : !okFinals.length ? "Your site didn't load" : wwwHop ? `${pretty(wwwHop.from)} → ${pretty(wwwHop.to)}` : `Lives at ${pretty(raw.home)}`,
    why: WHY.canonical });
  const homeCanon = raw.pages[0]?.canonical;
  const canonHost = (() => { try { return homeCanon ? new URL(homeCanon, raw.home ?? undefined).host : null; } catch { return null; } })();
  const homeHost = (() => { try { return raw.home ? new URL(raw.home).host : null; } catch { return null; } })();
  const missingCanon = read.filter((p) => !p.canonical);
  add({ id: "canonical-tag", group: "Basics", label: "Canonical tags match", status: canonHost && homeHost && canonHost !== homeHost ? "fix" : !read.length ? "unknown" : missingCanon.length ? "warn" : "pass",
    detail: canonHost && homeHost && canonHost !== homeHost ? `Home page says ${canonHost}, but the site lives at ${homeHost}` : !read.length ? NOPAGE : missingCanon.length ? `No canonical on ${missingCanon.map((p) => pathOf(p.url)).slice(0, 3).join(", ")}` : "Every page we checked has one", why: WHY.canonical });
  const http = raw.hosts.find((h) => h.from.startsWith("http://"));
  if (http) add({ id: "https", group: "Basics", label: "http goes to https", status: http.to?.startsWith("https://") ? "pass" : "fix", detail: http.to?.startsWith("https://") ? "Redirects" : "Plain http doesn't redirect", why: WHY.https });
  const h = raw.homeHtml; const home = raw.pages[0];
  const missing = [!home?.title && "title", !home?.description && "meta description", !h?.ogTitle && "og:title", !h?.ogImage && "og:image", !h?.lang && "lang"].filter(Boolean) as string[];
  const noDesc = read.filter((p) => !p.description).length;
  add({ id: "meta", group: "Basics", label: "Titles, descriptions and previews", status: !read.length ? "unknown" : missing.length ? "fix" : noDesc ? "warn" : "pass",
    detail: !read.length ? NOPAGE : missing.length ? `Home page missing: ${missing.join(", ")}` : noDesc ? `${plural(noDesc, "page")} without a meta description` : "Title, description, Open Graph and language set", why: WHY.meta });
  if (home?.ms !== undefined) {
    const slow = (home.ttfb ?? 0) > 800 || (home.ms ?? 0) > 2500 || (home.kb ?? 0) > 1500;
    add({ id: "speed", group: "Basics", label: "Home page loads fast", status: slow ? "warn" : "pass",
      detail: [home.ttfb !== undefined ? `First byte ${secs(home.ttfb)}` : null, `HTML in ${secs(home.ms ?? 0)}`, `${home.kb ?? 0} KB`].filter(Boolean).join(" · "), why: WHY.speed });
  }
  const scored = items.filter((i) => i.status !== "info" && i.status !== "unknown");
  return { site: raw.site, at, items, pass: scored.filter((i) => i.status === "pass").length, total: scored.length, bots: BOTS.map((b) => ({ ...b, allowed: !blockedOn(b).length })), raw };
}

// ---- drafts (copyable; robots and markup are made from facts, llms.txt is written by the customer's own AI) ---------
export type Brand = { company: string; site: string; pitch?: string; offerings?: string[]; logo?: string | null; sameAs?: string[] };

/** Lines to paste at the top of robots.txt: allow the search bots that are blocked, and list the sitemap. */
export function robotsDraft(r: Readiness, sitemapUrl?: string | null): string {
  const groups = r.raw.robots?.status === 200 ? parseRobots(r.raw.robots.text) : [];
  const paths = [...new Set(["/", ...r.raw.pages.map((p) => pathOf(p.url))])];
  // Allow wins a tie and the longest rule wins, so "Allow: /" undoes "Disallow: /", and an Allow for each blocked key
  // page undoes a shorter Disallow (e.g. Disallow: /blog/). Groups for the same bot are merged (RFC 9309).
  const blocked = BOTS.filter((b) => b.kind !== "training").map((b) => ({ b, on: paths.filter((p) => !allowed(groups, b.token, p)) })).filter((x) => x.on.length);
  const lines: string[] = [];
  if (blocked.length) {
    lines.push("# Let AI search and assistants read the site");
    for (const { b } of blocked) {
      // Only the pages "Allow: /" doesn't already open up get their own line.
      const after = [...groups, { agents: [b.token.toLowerCase()], rules: [{ allow: true, path: "/" }] }];
      lines.push(`User-agent: ${b.token}`, "Allow: /", ...paths.filter((p) => p !== "/" && !allowed(after, b.token, p)).map((p) => `Allow: ${p}`), "");
    }
    if (blocked.some(({ b }) => groups.some((g) => g.agents.includes(b.token.toLowerCase())))) lines.push("# Where a bot already has its own group above, delete its Disallow lines there", "");
  }
  const sm = sitemapUrl ?? (r.raw.home ? `${new URL(r.raw.home).origin}/sitemap.xml` : null);
  if (sm && !robotsSitemapLines(r.raw.robots?.text ?? "").length) lines.push(`Sitemap: ${sm}`);
  return lines.join("\n").trim() || "# Nothing to add: every AI search bot is allowed and your sitemap is listed";
}

/** JSON-LD for the home page: Organization + WebSite, and a Service per offering when Product/Service is missing. */
export function jsonLdDraft(r: Readiness, b: Brand): string {
  const origin = r.raw.home ? new URL(r.raw.home).origin : `https://${b.site}`;
  const types = new Set(r.raw.pages.flatMap((p) => p.types));
  const sameAs = [...new Set([...(b.sameAs ?? []), ...(r.raw.homeHtml?.sameAs ?? []), ...(r.raw.homeHtml?.profiles ?? [])])].slice(0, 8);
  const org: Record<string, unknown> = { "@type": "Organization", "@id": `${origin}/#organization`, name: b.company, url: `${origin}/` };
  const logo = b.logo ?? r.raw.homeHtml?.ogImage; if (logo) org.logo = logo;
  if (b.pitch) org.description = b.pitch;
  if (sameAs.length) org.sameAs = sameAs;
  const graph: Record<string, unknown>[] = [org, { "@type": "WebSite", "@id": `${origin}/#website`, url: `${origin}/`, name: b.company, publisher: { "@id": `${origin}/#organization` } }];
  if (!["Product", "Service", "SoftwareApplication", "WebApplication"].some((t) => types.has(t)))
    for (const o of (b.offerings ?? []).slice(0, 5)) graph.push({ "@type": "Service", name: o, provider: { "@id": `${origin}/#organization` }, url: `${origin}/` });
  return `<script type="application/ld+json">\n${JSON.stringify({ "@context": "https://schema.org", "@graph": graph }, null, 2)}\n</script>`;
}

/** A starting llms.txt from the sitemap: the customer's AI fills in the summary and one line per link. */
export function llmsSkeleton(b: Brand, pages: { url: string; title?: string | null }[]): string {
  const bySection = new Map<string, { url: string; title: string }[]>();
  const name = (u: string, t?: string | null) => t?.trim() || decodeURIComponent(pathOf(u).replace(/\/+$/, "").split("/").pop() || "Home").replace(/[-_]+/g, " ").replace(/^./, (c) => c.toUpperCase());
  for (const p of pages.slice(0, 60)) {
    const seg = pathOf(p.url).split("/").filter(Boolean);
    const sec = seg.length <= 1 ? "Pages" : seg[0]!.replace(/[-_]+/g, " ").replace(/^./, (c) => c.toUpperCase());
    if (!bySection.has(sec)) bySection.set(sec, []);
    bySection.get(sec)!.push({ url: p.url, title: name(p.url, p.title) });
  }
  const out = [`# ${b.company}`, "", `> ${b.pitch ?? `What ${b.company} does, in one or two sentences.`}`, ""];
  for (const [sec, list] of bySection) { out.push(`## ${sec}`, ""); for (const p of list.slice(0, 20)) out.push(`- [${p.title}](${p.url})`); out.push(""); }
  return out.join("\n").trim() + "\n";
}

/** What the customer's own AI is asked to write (it never sees anything private: public pages and the brand line). */
export function llmsPrompt(b: Brand, skeleton: string): string {
  return [
    `Write the llms.txt file for ${b.company} (${b.site}), following llmstxt.org exactly:`,
    "- First line: # and the company name. Then one > line: what the company does and for whom, plain and specific.",
    "- Then ## sections. Each is a list of links: - [Name](url): one short line on what that page answers.",
    "- Keep the best 15 to 40 pages: product, pricing, use cases, comparisons, docs, key guides. Put the rest under ## Optional.",
    "- Use only the addresses below. Don't invent pages, numbers, customers or claims. No marketing fluff.",
    b.offerings?.length ? `- What they sell: ${b.offerings.join("; ")}.` : "",
    "Reply with the file only, no code fences, nothing before or after.",
    "",
    "Pages from the sitemap (a starting draft):",
    skeleton,
  ].filter(Boolean).join("\n");
}

/** Strip a reply to the file: code fences and chat around it dropped. */
export function cleanLlms(reply: string): string {
  let t = String(reply ?? "").trim();
  const fence = t.match(/```(?:markdown|md|text)?\s*\n([\s\S]*?)```/); if (fence) t = fence[1]!.trim();
  const at = t.search(/^#\s+\S/m); if (at > 0) t = t.slice(at);
  return t.trim() + "\n";
}
