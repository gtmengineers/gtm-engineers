// Personalization tags for ABM pages. A tag sits inside any text field as {{key|fallback}}: each target account's
// value goes in, else the fallback, else (no fallback) the field counts as missing for that account. Shared by the
// editor (chips, menu, preview, checks) and the server renderer. Older pages wrote "[Company]" in the words and
// "{company}" in a part's text: both are read as tags (migrateText).
import type { Account } from "./abm-flow";

export type TagGroup = "Company" | "Person" | "Research" | "Your company";
export type TagDef = { key: string; label: string; group: TagGroup; hint: string; fallback: string; image?: boolean };

/** Every tag, in menu order. `fallback` is the one suggested when the tag is inserted (changeable inline). */
export const TAGS: TagDef[] = [
  { key: "company.name", label: "Company name", group: "Company", hint: "The account’s name", fallback: "your team" },
  { key: "company.website", label: "Website", group: "Company", hint: "Their domain, like acme.com", fallback: "your site" },
  { key: "company.industry", label: "Industry", group: "Company", hint: "From the account list", fallback: "your industry" },
  { key: "company.size", label: "Size", group: "Company", hint: "People at the company, like “296 people”", fallback: "your team" },
  { key: "company.city", label: "City", group: "Company", hint: "Head office city, from enrichment", fallback: "your area" },
  { key: "company.country", label: "Country", group: "Company", hint: "Head office country", fallback: "your market" },
  { key: "company.logo", label: "Logo", group: "Company", hint: "Their logo, for picture fields", fallback: "", image: true },
  { key: "person.first_name", label: "First name", group: "Person", hint: "The main contact in the buying group (the champion, else the first found)", fallback: "there" },
  { key: "person.title", label: "Job title", group: "Person", hint: "The main contact’s job title", fallback: "your team" },
  { key: "research.pain", label: "Their pain", group: "Research", hint: "The problem research found (gaps, what they need)", fallback: "" },
  { key: "research.priority", label: "Their priority", group: "Research", hint: "What they’re working toward, from their site, posts and job ads", fallback: "" },
  { key: "research.signal", label: "Recent signal", group: "Research", hint: "The newest finding: hiring, funding, a launch, a new office", fallback: "" },
  { key: "research.tech", label: "Their tech", group: "Research", hint: "Tools and partners research found", fallback: "" },
  { key: "you.name", label: "Your company", group: "Your company", hint: "Your brand name", fallback: "" },
  { key: "you.case_study", label: "Matching case study", group: "Your company", hint: "Your best customer result for their industry", fallback: "" },
  { key: "you.customer", label: "Matching customer", group: "Your company", hint: "A customer of yours in their industry", fallback: "teams like yours" },
  { key: "you.customer_logo", label: "Matching customer logo", group: "Your company", hint: "That customer’s logo, for picture fields", fallback: "", image: true },
  { key: "you.quote", label: "Matching quote", group: "Your company", hint: "A customer quote, their industry first", fallback: "" },
];
export const TAG = Object.fromEntries(TAGS.map((t) => [t.key, t])) as Record<string, TagDef>;
export const GROUPS: TagGroup[] = ["Company", "Person", "Research", "Your company"];
export const GROUP_TINT: Record<TagGroup, string> = { Company: "#7c3aed", Person: "#0a66c2", Research: "#0b7d55", "Your company": "#b45309" };

/** One tag in text: {{key}} or {{key|fallback}}. Keys are lower case with a dot. */
export const TAG_RE = /\{\{\s*([a-z_]+\.[a-z_]+)\s*(?:\|([^{}]*))?\}\}/g;
export type Seg = { t: "text"; v: string } | { t: "tag"; key: string; fb: string };
export function parseTags(s: string): Seg[] {
  const out: Seg[] = []; let last = 0;
  for (const m of String(s ?? "").matchAll(TAG_RE)) {
    if (m.index! > last) out.push({ t: "text", v: s.slice(last, m.index) });
    out.push({ t: "tag", key: m[1]!, fb: (m[2] ?? "").trim() }); last = m.index! + m[0].length;
  }
  if (last < String(s ?? "").length) out.push({ t: "text", v: s.slice(last) });
  return out;
}
export const tagText = (key: string, fb: string) => `{{${key}${fb ? `|${fb.replace(/[{}|]/g, "")}` : ""}}}`;
export const hasTags = (s: string | undefined) => { TAG_RE.lastIndex = 0; return !!s && /\{\{\s*[a-z_]+\.[a-z_]+/.test(s); };
export const tagsIn = (s: string | undefined) => parseTags(s ?? "").filter((x): x is Extract<Seg, { t: "tag" }> => x.t === "tag");

/** Markers the preview turns into highlights (never sent to a real visitor). */
export const HL = { tag: "", fb: "", end: "", ai: "" };
export const stripHL = (s: string) => s.replace(/[-]/g, "");

/** Text with every tag filled: the account's value, else the tag's fallback. `missing` lists tags that had neither. */
export function fillTags(s: string, vals: Record<string, string> | null | undefined, o: { highlight?: boolean } = {}): { text: string; missing: string[]; fallbacks: string[] } {
  const missing: string[] = [], fallbacks: string[] = [];
  const text = String(s ?? "").replace(TAG_RE, (_, key: string, fb?: string) => {
    const v = vals?.[key]?.trim();
    if (v) return o.highlight ? `${HL.tag}${v}${HL.end}` : v;
    const f = (fb ?? "").trim();
    if (f) { fallbacks.push(key); return o.highlight ? `${HL.fb}${f}${HL.end}` : f; }
    missing.push(key); return "";
  });
  return { text: missing.length ? text.replace(/\s{2,}/g, " ").replace(/\s+([,.!?:;])/g, "$1").trim() : text, missing, fallbacks };
}

/** Old words read as tags: "[Company]" (template words) and "{company}" (a part's text). Other [blanks] stay blanks. */
const OLD_BRACKET: Record<string, string> = { company: "company.name", "company name": "company.name", industry: "company.industry", website: "company.website", "first name": "person.first_name", "job title": "person.title" };
const OLD_CURLY: Record<string, string> = { company: "company.name", industry: "company.industry", size: "company.size", you: "you.name" };
export function migrateText(s: string): string {
  if (!s || !/[[{]|× Your company/.test(s)) return s;
  return s
    .replace(/× Your company\b/g, "× {{you.name}}")
    .replace(/\[(company|company name|industry|website|first name|job title)\]/gi, (_, k: string) => { const key = OLD_BRACKET[k.toLowerCase()]!; return tagText(key, TAG[key]!.fallback); })
    .replace(/(^|[^{])\{(company|industry|size|you)\}(?!\})/g, (_, pre: string, k: string) => `${pre}${tagText(OLD_CURLY[k]!, TAG[OLD_CURLY[k]!]!.fallback)}`);
}

// ---- what an account has -------------------------------------------------------------------------------------------------
const COUNTRIES = ["United States", "United Kingdom", "Canada", "Germany", "France", "India", "Australia", "Netherlands", "Ireland", "Spain", "Singapore", "Sweden", "Brazil", "Japan", "USA", "UK"];
const COUNTRY_OF_CITY: Record<string, string> = { london: "United Kingdom", manchester: "United Kingdom", "new york": "United States", austin: "United States", boston: "United States", chicago: "United States", denver: "United States", reno: "United States", seattle: "United States", "san francisco": "United States", toronto: "Canada", berlin: "Germany", dublin: "Ireland", amsterdam: "Netherlands" };
/** "London and New York" → London, United Kingdom; "United States" → no city. */
export function placeParts(place: string | undefined): { city?: string; country?: string } {
  const p = String(place ?? "").trim(); if (!p || p === "–") return {};
  const first = p.split(/\s+and\s+|,|·|\//)[0]!.trim();
  const isCountry = (x: string) => COUNTRIES.some((c) => c.toLowerCase() === x.toLowerCase());
  if (isCountry(p)) return { country: p === "USA" ? "United States" : p === "UK" ? "United Kingdom" : p };
  const last = p.split(",").map((x) => x.trim()).pop()!;
  return { city: first, country: isCountry(last) && last !== first ? last : COUNTRY_OF_CITY[first.toLowerCase()] };
}
export const sizeWord = (n?: number) => (!n ? "" : n >= 1000 ? `${Math.round(n / 100) / 10}k people` : `${n} people`);
export const logoOf = (domain?: string) => (domain ? `https://www.google.com/s2/favicons?domain=${encodeURIComponent(domain)}&sz=128` : "");
const firstName = (n: string) => { const w = n.trim().split(/\s+/)[0] ?? ""; return w.length > 1 && !/\.$/.test(w) ? w : ""; };
const nf = (t?: string) => (t && t !== "Not found" && t !== "–" ? t.trim() : "");

/** The account's side of the tags, from the ABM account (list, enrichment, buying group, research report, findings). */
export function accountTags(a: Partial<Account> & { name: string; domain?: string }): Record<string, string> {
  const r = a.research, rep = a.report;
  const { city, country } = placeParts(a.place);
  const champ = (a.people ?? []).find((p) => p.role === "Champion") ?? (a.people ?? [])[0];
  const newest = [...(a.findings ?? [])].sort((x, y) => (y.at ?? "").localeCompare(x.at ?? ""))[0];
  const row = (rows: [string, string][] | undefined, ...keys: string[]) => (rows ?? []).find(([k]) => keys.includes(k.toLowerCase()))?.[1];
  const v: Record<string, string> = {
    "company.name": a.name, "company.website": a.domain ?? "", "company.industry": a.industry ?? "", "company.size": sizeWord(a.employees),
    "company.city": city ?? "", "company.country": country ?? "", "company.logo": logoOf(a.domain),
    "person.first_name": champ ? firstName(champ.name) : "", "person.title": champ?.title ?? "",
    "research.pain": nf(rep?.gaps?.text) || nf(r?.help?.[0]?.goal),
    "research.priority": nf(r?.goal) || nf(rep?.business?.text),
    "research.signal": nf(newest?.title) || nf(rep?.signals?.[0]?.text),
    "research.tech": nf(row(r?.howSell, "tech", "stack", "tools", "partners")) || nf(row(r?.doing, "tech", "stack")),
  };
  return Object.fromEntries(Object.entries(v).filter(([, x]) => !!x));
}

export type Proof = { fact: string; type: string; topics: string[]; source: string };
/** Your side of the tags for one account: your name, and the proof and customer that match its industry. */
export function youTags(you: string, industry: string | undefined, proof: Proof[], customers: { name: string; industry?: string; domain?: string }[]): Record<string, string> {
  const ind = (industry ?? "").toLowerCase();
  const on = (p: Proof) => !!ind && (p.topics.some((t) => t.toLowerCase().includes(ind)) || p.fact.toLowerCase().includes(ind));
  const best = (type: string) => [...proof].filter((p) => p.type === type).sort((a, b) => Number(on(b)) - Number(on(a)))[0];
  const cs = best("case study") ?? best("number"), qt = best("quote");
  const cust = customers.find((c) => !!ind && (c.industry ?? "").toLowerCase() === ind) ?? customers[0];
  const v: Record<string, string> = { "you.name": you, "you.case_study": cs?.fact ?? "", "you.quote": qt?.fact ?? "", "you.customer": cust?.name ?? "", "you.customer_logo": logoOf(cust?.domain) };
  return Object.fromEntries(Object.entries(v).filter(([, x]) => !!x && x !== "Your company"));
}

// ---- demo: Fernway's own side (demo workspaces keep ABM in the browser; the server shows the same sample) --------------
export const DEMO_YOU = {
  you: "Fernway", offer: "Contract management software", buyer: "Head of Operations and Finance",
  proof: [
    { fact: "Brightline went from 11 missed renewals a year to 0", type: "case study", topics: ["agencies", "marketing"], source: "Brightline story" },
    { fact: "Northwind Health cut contract review time by 60% across 4 clinics", type: "case study", topics: ["health", "healthcare"], source: "Northwind story" },
    { fact: "Carta Freight found $240k in auto-renewing vendor contracts in month one", type: "case study", topics: ["logistics", "transport"], source: "Carta Freight story" },
    { fact: "Kestrel Software moved 900 contracts out of shared drives in a week", type: "case study", topics: ["software", "saas"], source: "Kestrel story" },
    { fact: "“We haven’t missed a notice date since.” Mia T., COO, Brightline", type: "quote", topics: ["agencies"], source: "Brightline" },
    { fact: "“Renewals used to live in three spreadsheets. Now one list, one owner.” Dev S., Finance, Carta Freight", type: "quote", topics: ["logistics"], source: "Carta Freight" },
  ] as Proof[],
  customers: [
    { name: "Brightline", industry: "Agencies", domain: "brightline.com" }, { name: "Northwind Health", industry: "Healthcare", domain: "northwindhealth.com" },
    { name: "Carta Freight", industry: "Logistics", domain: "cartafreight.com" }, { name: "Kestrel Software", industry: "Software", domain: "kestrel.io" },
  ],
};
/** Demo accounts get a head-office city for most (a few left without, so the missing-value checks show). */
const DEMO_CITIES = ["Austin", "London", "Boston", "", "Chicago", "Denver", "Toronto", "Seattle", "", "New York", "Reno", "Dublin", "Berlin", "", "Amsterdam", "San Francisco", "Manchester", "", "Austin", "Boston"];
export function demoPlace(i: number, place: string) { const c = DEMO_CITIES[i % DEMO_CITIES.length]; return place.includes(" and ") || !c ? place : `${c}, ${COUNTRY_OF_CITY[c.toLowerCase()] ?? place}`; }

// ---- checks across the page's accounts ------------------------------------------------------------------------------------
export type Gap = { field: string; label: string; key: string; tag: string; missing: string[]; fallback: string };
/** For each field and tag: which accounts have no value (they see the fallback, or the field is left short). */
export function tagGaps(fields: { id: string; label: string; text: string }[], accounts: { id: string; name: string; tags?: Record<string, string> }[]): Gap[] {
  const out: Gap[] = [];
  for (const f of fields) for (const t of tagsIn(f.text)) {
    if (out.some((g) => g.field === f.id && g.key === t.key)) continue;
    const missing = accounts.filter((a) => !a.tags?.[t.key]?.trim()).map((a) => a.name);
    if (missing.length) out.push({ field: f.id, label: f.label, key: t.key, tag: TAG[t.key]?.label ?? t.key, missing, fallback: t.fb });
  }
  return out;
}
