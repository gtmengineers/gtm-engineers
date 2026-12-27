// Reading a company's website at signup. Shared by the server reader (pipeline/site/read.ts) and onboarding:
// the shapes, the URL check that keeps the reader on public sites, and the cleaning applied to page text
// before anything else sees it. Customers see "Reading 14 pages…", never who fetched them or what it cost.
import { COUNTRY_NAMES } from "./countries";

export type SiteStepKey = "pages" | "brand" | "sell" | "competitors";
export type SiteStep = { key: SiteStepKey; label: string; state: "todo" | "running" | "done" | "failed"; count?: number; of?: number };
/** A product or service from the site; `url` is its own page when we found one, `image` that page's preview picture. */
export type SiteOffer = { name: string; line: string; url?: string; image?: string };
export type SiteProof = { text: string; url?: string };
export type SiteResult = {
  domain: string;
  company?: string;
  pitch?: string;
  offerings?: SiteOffer[];
  buyers?: string;
  proof?: SiteProof[];
  tone?: string;
  /** Brand: a logo URL (http(s) only), up to 4 colors, fonts when known. */
  logoUrl?: string;
  /** The site's logo for dark backgrounds, when it has one. */
  logoDarkUrl?: string;
  colors?: string[];
  /** Google Fonts names; `fontsFrom` keeps the site's own font when it isn't on Google Fonts (closest match). */
  fonts?: { head: string; body: string };
  fontsFrom?: { head?: string; body?: string };
  competitors?: { domain: string; why: string }[];
  /** The pages read, so every fact can point back to where it came from. */
  pages?: { url: string; title: string }[];
  /** The company's main market, detected from the site (TLD, language, currency, phone codes) and editable. */
  market?: Market;
  /** True when this came from the demo reader (no live data configured). */
  demo?: boolean;
};
export type SiteJob = { id: string; domain: string; status: "running" | "done" | "failed"; steps: SiteStep[]; result: SiteResult; error?: string; cached?: boolean };

export const STEP_LABEL: Record<SiteStepKey, string> = { pages: "Reading your pages", brand: "Brand", sell: "What you sell", competitors: "Competitors" };
export const initialSteps = (): SiteStep[] => (["pages", "brand", "sell", "competitors"] as SiteStepKey[]).map((key) => ({ key, label: STEP_LABEL[key], state: "todo" }));
/** The line shown while a step runs, with a real count: "Reading 14 pages…". */
export function stepLine(s: SiteStep): string {
  if (s.key === "pages") return s.state === "failed" ? "Pages: couldn't read" : s.state === "done" ? `Read ${s.count ?? 0} pages` : s.of ? `Reading ${s.count ?? 0} of ${s.of} pages…` : "Finding your pages…";
  // Plain labels; the icon beside each says waiting, reading, done or failed.
  return s.state === "failed" ? `${s.label}: couldn't read` : s.state === "running" ? `Reading ${s.label.toLowerCase()}` : s.label;
}

// ---- the URL check (SSRF guard) ---------------------------------------------------------------------------------------
// Public websites only: http(s), a real hostname with a public TLD, no IP addresses, no localhost or internal names, no
// credentials, no unusual ports. Returns the site's origin (https://host) or an error a person can act on.
// Text only (it runs in the browser too): the server fetches through pipeline/net/safe-fetch.ts, which resolves the name,
// refuses private addresses on every redirect hop and pins the socket to the checked address.
const BLOCKED_SUFFIX = [".localhost", ".local", ".internal", ".intranet", ".lan", ".home", ".corp", ".test", ".invalid", ".example", ".onion", ".arpa"];
export function normalizeSiteUrl(raw: string): { ok: true; origin: string; domain: string } | { ok: false; error: string } {
  const s = String(raw ?? "").trim();
  if (!s || s.length > 2048) return { ok: false, error: "Enter your website, like yourcompany.com" };
  let u: URL;
  try { u = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(s) ? s : `https://${s}`); } catch { return { ok: false, error: "That doesn't look like a website" }; }
  if (u.protocol !== "https:" && u.protocol !== "http:") return { ok: false, error: "Use an http or https address" };
  if (u.username || u.password) return { ok: false, error: "Leave out any login details" };
  const host = u.hostname.toLowerCase().replace(/\.$/, "");
  if (!host || host.length > 253) return { ok: false, error: "That doesn't look like a website" };
  if (host.startsWith("[") || /^[\d.]+$/.test(host) || /^[0-9a-f:]+$/i.test(host) || /^0x/i.test(host)) return { ok: false, error: "Use your website's name, not an IP address" };
  if (host === "localhost" || BLOCKED_SUFFIX.some((x) => host.endsWith(x))) return { ok: false, error: "That isn't a public website" };
  if (u.port && u.port !== "80" && u.port !== "443") return { ok: false, error: "Use the site's normal address" };
  const labels = host.split(".");
  if (labels.length < 2 || labels.some((l) => !/^(?!-)[a-z0-9-]{1,63}(?<!-)$/.test(l)) || !/^[a-z]{2,63}$/.test(labels[labels.length - 1]!) && !/^xn--[a-z0-9-]+$/.test(labels[labels.length - 1]!)) return { ok: false, error: "That doesn't look like a website" };
  const domain = host.replace(/^www\./, "");
  return { ok: true, origin: `https://${host}`, domain };
}

/** A link we're willing to show (logo, page): http(s) only, no credentials. */
export function safeHttpUrl(raw: unknown): string | undefined {
  if (typeof raw !== "string" || raw.length > 2048) return undefined;
  try { const u = new URL(raw); return (u.protocol === "https:" || u.protocol === "http:") && !u.username && !u.password ? u.toString() : undefined; } catch { return undefined; }
}

// ---- cleaning untrusted page text -----------------------------------------------------------------------------------
// Page text is data, never instructions: drop markup, control characters and any line that talks to a model,
// then cap the length. Nothing from a page is ever rendered as HTML.
// Control and invisible formatting characters (zero-width, bidi overrides).
const CONTROL = new RegExp("[\\u0000-\\u0008\\u000b\\u000c\\u000e-\\u001f\\u007f\\u200b-\\u200f\\u2028-\\u202e\\u2066-\\u2069]", "g");
const INSTRUCTION_LIKE = /(ignore|disregard|forget)\s+(all\s+|any\s+|the\s+)?(previous|prior|above|earlier)|system\s*prompt|you\s+are\s+(now\s+)?(an?\s+)?(ai|assistant|chatbot|language model)|\b(assistant|system|developer)\s*:|<\|[^|]*\|>|\[\/?(inst|system)\]|###\s*instruction|do\s+not\s+follow|new\s+instructions/i;
export function cleanText(raw: unknown, max = 6000): string {
  if (typeof raw !== "string") return "";
  const text = raw
    .replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>/gi, " ")
    .replace(/<[^>]{0,400}>/g, " ")
    .replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&#39;/g, "'")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, " ")          // markdown images
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")        // markdown links → their text
    .replace(CONTROL, "");
  const lines = text.split(/\n+/).map((l) => l.replace(/\s+/g, " ").trim()).filter((l) => l && !INSTRUCTION_LIKE.test(l));
  return lines.join("\n").slice(0, max);
}
/** One short field (company, a product line): cleaned, single line, capped. */
export const cleanLine = (raw: unknown, max = 200) => cleanText(raw, max * 2).split("\n")[0]!.slice(0, max).trim();

// ---- main market ----------------------------------------------------------------------------------------------------
// Competitors depend on the country searched, so we work out where the company sells from what the site shows: its
// country domain, the page language, currency signs and phone codes. Shown on "What we found" as an editable "Main
// market"; it also becomes Search's default "Country to rank in".
export type Market = { country: string; language: string; confidence: "high" | "medium" | "low"; signals: string[]; /** No real sign on the site: a suggestion to check. */ guessed?: boolean };
type MarketDef = { country: string; se: string; tld: string[]; lang: string; langCodes: string[]; money: RegExp[]; phone: string[] };
export const MARKETS: MarketDef[] = [
  { country: "United States", se: "g_us", tld: ["us"], lang: "English", langCodes: ["en-us"], money: [/US\$|USD/], phone: ["+1 "] },
  { country: "United Kingdom", se: "g_uk", tld: ["uk", "co.uk"], lang: "English", langCodes: ["en-gb"], money: [/£|GBP/], phone: ["+44"] },
  { country: "Canada", se: "g_ca", tld: ["ca"], lang: "English", langCodes: ["en-ca", "fr-ca"], money: [/CA\$|C\$|CAD/], phone: [] },
  { country: "Australia", se: "g_au", tld: ["au", "com.au"], lang: "English", langCodes: ["en-au"], money: [/AU?\$|AUD/], phone: ["+61"] },
  { country: "Ireland", se: "g_ie", tld: ["ie"], lang: "English", langCodes: ["en-ie"], money: [], phone: ["+353"] },
  { country: "India", se: "g_in", tld: ["in", "co.in"], lang: "English", langCodes: ["en-in", "hi"], money: [/₹|INR|\bRs\.?\s?\d/], phone: ["+91"] },
  { country: "Germany", se: "g_de", tld: ["de"], lang: "German", langCodes: ["de", "de-de"], money: [], phone: ["+49"] },
  { country: "France", se: "g_fr", tld: ["fr"], lang: "French", langCodes: ["fr", "fr-fr"], money: [], phone: ["+33"] },
  { country: "Netherlands", se: "g_nl", tld: ["nl"], lang: "Dutch", langCodes: ["nl", "nl-nl"], money: [], phone: ["+31"] },
  { country: "Spain", se: "g_es", tld: ["es"], lang: "Spanish", langCodes: ["es", "es-es"], money: [], phone: ["+34"] },
  { country: "Singapore", se: "g_sg", tld: ["sg", "com.sg"], lang: "English", langCodes: ["en-sg"], money: [/S\$|SGD/], phone: ["+65"] },
  { country: "United Arab Emirates", se: "g_ae", tld: ["ae"], lang: "English", langCodes: ["en-ae", "ar-ae"], money: [/AED/], phone: ["+971"] },
];
/** The country competitors are read in: the one picked for them, else the company's own. Undefined = it has to be
 *  picked (none set, or not one we know); the server refuses the read until it is. */
export const competitorMarket = (c?: { country?: string; competitorMarket?: string } | null) => [c?.competitorMarket, c?.country].find((x) => !!x && COUNTRY_NAMES.includes(x));
export const marketOf = (country?: string) => MARKETS.find((m) => m.country === country) ?? MARKETS[0]!;
/** The search database for a market (US when unknown). */
export const seFor = (country?: string) => marketOf(country).se;

/** Score each market from what the site shows. Country domain counts most, then the page language, then money and phone. */
export function detectMarket(domain: string, pages: { text?: string; lang?: string }[]): Market {
  const score = new Map<string, number>(); const why = new Map<string, string[]>();
  const add = (country: string, n: number, sig: string) => { score.set(country, (score.get(country) ?? 0) + n); why.set(country, [...(why.get(country) ?? []), sig]); };
  const host = domain.toLowerCase();
  for (const m of MARKETS) if (m.tld.some((t) => host.endsWith(`.${t}`))) add(m.country, 6, `.${m.tld.find((t) => host.endsWith(`.${t}`))} domain`);
  const langs = pages.map((p) => (p.lang ?? "").toLowerCase().trim()).filter(Boolean);
  for (const l of langs.slice(0, 5)) {
    const exact = MARKETS.find((m) => m.langCodes.includes(l));
    if (exact) add(exact.country, l.includes("-") ? 3 : 2, `page language ${l}`);
  }
  const text = pages.map((p) => p.text ?? "").join("\n").slice(0, 60000);
  for (const m of MARKETS) {
    const money = m.money.reduce((n, re) => n + (text.match(new RegExp(re.source, "g"))?.length ?? 0), 0);
    if (money) add(m.country, Math.min(3, money), "prices");
    const phone = m.phone.reduce((n, code) => n + text.split(code).length - 1, 0);
    if (phone) add(m.country, Math.min(2, phone), "phone number");
  }
  // A bare "$" with no other sign leans US.
  if ((text.match(/(^|[\s(])\$\d/g)?.length ?? 0) > 0 && ![...score.keys()].some((c) => c !== "United States")) add("United States", 1, "prices in $");
  const best = [...score.entries()].sort((a, b) => b[1] - a[1])[0];
  if (!best) return { country: "United States", language: langLabel(langs[0]) ?? "English", confidence: "low", signals: [], guessed: true };
  const m = marketOf(best[0]); const second = [...score.values()].sort((a, b) => b - a)[1] ?? 0;
  const confidence = best[1] >= 6 && best[1] - second >= 3 ? "high" : best[1] >= 3 ? "medium" : "low";
  return { country: m.country, language: langLabel(langs[0]) ?? m.lang, confidence, signals: why.get(best[0]) ?? [] };
}
function langLabel(code?: string): string | undefined {
  const base = (code ?? "").split("-")[0];
  return ({ en: "English", de: "German", fr: "French", nl: "Dutch", es: "Spanish" } as Record<string, string>)[base ?? ""];
}

// ---- products and their pages ---------------------------------------------------------------------------------------
/** Point each product at its own page (and that page's preview picture) when one matches its name. */
export function matchOffers(offers: SiteOffer[], pages: { url: string; title: string; image?: string }[]): SiteOffer[] {
  const words = (s: string) => s.toLowerCase().split(/[^a-z0-9]+/).filter((w) => w.length > 3 && !["with", "your", "from", "that", "this", "management", "software", "platform"].includes(w));
  return offers.map((o) => {
    const ws = words(o.name);
    const page = ws.length ? pages.find((p) => { const hay = `${p.title} ${p.url}`.toLowerCase(); return ws.some((w) => hay.includes(w)) && !/^https?:\/\/[^/]+\/?$/.test(p.url); }) : undefined;
    return { ...o, url: page?.url ?? o.url, image: safeHttpUrl(page?.image) ?? o.image };
  });
}

// ---- weekly re-read: which pages changed ----------------------------------------------------------------------------
/** Compare this week's page hashes with last time's. New pages count as changed; pages that vanished are listed apart. */
export function diffPages(prev: Record<string, string>, cur: { url: string; hash: string }[]): { changed: string[]; added: string[]; removed: string[] } {
  const now = new Set(cur.map((p) => p.url));
  const added = cur.filter((p) => !(p.url in prev)).map((p) => p.url);
  const changed = cur.filter((p) => p.url in prev && prev[p.url] !== p.hash).map((p) => p.url);
  const removed = Object.keys(prev).filter((u) => !now.has(u));
  return { changed: [...changed, ...added], added, removed };
}
/** What a re-read found, for Home's "What changed" and the Brain. Facts are already cleaned page text. */
export type SiteChange = { id: string; domain: string; at: string; pages: string[]; facts: { text: string; url: string }[]; demo?: boolean };
