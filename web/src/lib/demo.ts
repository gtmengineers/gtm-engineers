import { keywordCase, keywordTitle } from "./keyword-title";
// Demo data: a made-up company (Fernway) and generators that stand in for the real calls (keyword data, Search
// Console, the customer's Claude, GitHub, Webflow). Only demo mode loads this file in the browser (lib/demo-lazy.ts);
// the real helpers live in lib/search-kit.ts.
import type { PageCheck, SitePage, Gap, Topic, AiResult, Block, Candidate, Competitor, Context, Flag, Member, Outline, ProofItem, Prompt, Research, WeekResult } from "./types";
import { ENGINES, PLACEHOLDER, pageKind, type PageKind } from "./search-kit";
import { uid } from "./uid";

export function demoContext(site: string): Context {
  const host = site.replace(/^https?:\/\//, "").replace(/\/.*$/, "") || "fernway.io";
  return {
    site: host,
    company: "Fernway",
    offerings: ["Contract management software", "Contract templates and clause library", "Renewal reminders", "E-signature"],
    buyers: "Operations and legal leads at 10–200 person companies without a full legal team",
    country: "United States",
    language: "English",
    sellerType: "product",
    voice: "Plain, practical, a little dry. Short sentences. No legal jargon unless it's explained.",
    productFacts: [
      "Stores every contract in one searchable place",
      "Sends renewal reminders 90, 60 and 30 days before a contract renews",
      "Has a clause library and 40 templates",
      "Has built-in e-signature",
      "Approval workflows route a contract to the right person",
      "Does NOT negotiate contracts or give legal advice",
    ],
  };
}

/** The demo workspace's team (Board cards need a human assignee). You own it; teammates approve their agents. */
export const demoMembers = (): Member[] => [
  { email: "you", role: "Owner", state: "active" },
  { email: "maya@fernway.io", name: "Maya Chen", role: "Member", state: "active", access: { search: "approve", social: "view" }, lastActive: "2h ago" },
  { email: "dan@fernway.io", name: "Dan Ortiz", role: "Member", state: "active", card: "marketing", access: { social: "approve", newsletter: "approve", creatives: "approve" }, lastActive: "yesterday" },
  { email: "paige@fernway.io", name: "Paige Shaw", role: "Member", state: "active", card: "sdr", access: { outbound: "approve" }, lastActive: "today" },
];

export const demoProofSources = [
  { kind: "drive" as const, label: "Customer stories 2026 (Google Drive)" },
  { kind: "youtube" as const, label: "How Brightline cut renewal misses (YouTube)" },
  { kind: "notion" as const, label: "Product facts and numbers (Notion)" },
];

export function demoProofItems(sourceIds: string[]): ProofItem[] {
  const [a, b, c] = sourceIds;
  return [
    { id: uid(), sourceId: a!, fact: "Brightline (80 people) went from 11 missed renewals a year to 0 in the first 12 months.", type: "case study", date: "2026-03", topics: ["renewals", "contract management"] },
    { id: uid(), sourceId: a!, fact: "Corvo's ops team cut contract approval time from 6 days to 1.5 days.", type: "case study", date: "2026-05", topics: ["approval workflow", "contract management"] },
    { id: uid(), sourceId: b!, fact: "Video: Brightline's COO walks through their renewal calendar (4 min).", type: "video", date: "2026-04", topics: ["renewals"] },
    { id: uid(), sourceId: c!, fact: "Customers find a contract in 8 seconds on average with search (Fernway product data, Sep 2026).", type: "number", date: "2026-09", topics: ["contract management", "repository"] },
    { id: uid(), sourceId: c!, fact: "The clause library has 40 templates reviewed by Hale & Rook LLP.", type: "number", date: "2026-08", topics: ["templates", "clauses"] },
    { id: uid(), sourceId: a!, fact: "“We stopped living in spreadsheets.” — Dana Ortiz, Head of Ops, Corvo", type: "quote", date: "2026-05", topics: ["contract management"] },
  ];
}

export function demoCompetitors(): Competitor[] {
  return [
    { domain: "ironclad.com", why: "Sells contract management software · named by ChatGPT for “best contract management software”", on: true },
    { domain: "pandadoc.com", why: "Sells contract and e-signature software · ranks for your main searches", on: true },
    { domain: "juro.com", why: "Sells contract software for small teams · named by ChatGPT", on: true },
    { domain: "contractworks.com", why: "Sells contract management software · ranks for your main searches", on: true },
    { domain: "spotdraft.com", why: "Sells contract software for in-house teams · named by ChatGPT and Gemini for “best contract management software”", on: true },
  ];
}

export function demoPrompts(): Prompt[] {
  return [
    "What's the best contract management software for a small business?",
    "Ironclad vs Juro for a 50-person company",
    "How do I stop missing contract renewals?",
    "Cheapest contract management tool with e-signature",
    "Do I need contract lifecycle management software?",
    "How to set up a contract approval workflow",
    "Best alternative to Ironclad for small teams",
    "Where can I get free contract templates I can trust?",
    "How should a small company store contracts?",
    "What is CLM software?",
  ].map((text) => ({ id: uid(), text, source: /vs|alternative|Ironclad|Juro/i.test(text) ? "Buyers comparing you with a competitor" : /best|cheapest|need/i.test(text) ? "Buyers choosing a tool (from what you sell)" : /renewal/i.test(text) ? "Your topic: Contract renewals" : /approval/i.test(text) ? "Your topic: Contract approvals" : /template/i.test(text) ? "Your topic: Templates and clauses" : "Your topic: Contract management" }));
}

type Seed = Omit<Candidate, "id" | "ticked">;
const S = (keyword: string, volume: number, tp: number, kd: number, bp: 0 | 1 | 2 | 3, contentType: string, level: 1 | 2 | 3 | 4 | 5, section: Candidate["section"], why: string, extra: Partial<Seed> = {}): Seed => ({
  keyword, related: [], volume, tp, kd, bp, bpWhy: ["Barely relates to what you sell", "You can mention the product", "The product helps a lot here", "The product is the answer"][bp]!, contentType, level, action: "new", aiOverview: false, why, section, ...extra,
});

export function demoCandidates(): Candidate[] {
  const seeds: Seed[] = [
    S("contract renewal reminder", 720, 1900, 18, 3, "How-to guide", 3, "quick", "You're #11 with /features/renewals. Small push to page 1.", { action: "improve", url: "/features/renewals", position: 11, related: ["contract renewal tracking", "renewal reminder software", "contract expiration alerts"], aiOverview: true }),
    S("contract management software for small business", 1300, 4600, 34, 3, "List of tools", 3, "quick", "You're #14. Buyers at your size search this.", { action: "improve", url: "/", position: 14, related: ["small business contract management", "simple contract management software"], aiOverview: true }),
    S("contract approval workflow", 880, 2400, 22, 3, "How-to guide", 3, "new", "Approvals are a core feature, and buyers search how to set them up.", { related: ["contract approval process", "contract routing"], aiOverview: true }),
    S("ironclad alternative", 590, 1200, 26, 3, "Comparison", 2, "new", "Buyers comparing. Ironclad is a named competitor.", { related: ["ironclad alternatives", "ironclad competitors"] }),
    S("what is contract lifecycle management", 2400, 6800, 41, 2, "Explainer", 3, "new", "Big topic. Product fits naturally.", { related: ["clm meaning", "contract lifecycle stages", "clm software"], aiOverview: true }),
    S("how to store contracts", 480, 1500, 12, 2, "How-to guide", 2, "new", "Easy to win, and storing contracts is what you do.", { related: ["contract storage", "where to keep contracts"] }),
    S("contract templates", 9900, 21000, 58, 2, "Template library", 2, "later", "Huge, but big sites own it. Needs more links first.", { related: ["free contract templates", "business contract template"] }),
    S("contract redlining", 1600, 3900, 47, 1, "Explainer", 3, "later", "You don't sell redlining.", { related: ["redline contract", "contract redlining software"] }),
    S("juro vs ironclad", 320, 700, 15, 1, "Comparison", 2, "later", "People want those two compared head to head, and naming competitors needs your yes.", { related: [] }),
    S("contract clause library", 390, 900, 19, 3, "Explainer", 3, "new", "You have a clause library and 40 templates (your product facts).", { related: ["clause library software", "standard contract clauses"] }),
    S("contract management best practices", 1000, 2700, 38, 2, "Guide", 3, "new", "Pillar page for the cluster.", { related: ["contract management tips", "contract management process"], aiOverview: true }),
    S("contract management certification", 1900, 2600, 30, 0, "Course list", 1, "notfor", "", { notForReason: "Courses: you don't sell training" }),
    S("contract manager jobs", 6600, 9000, 20, 0, "Job listings", 1, "notfor", "", { notForReason: "Job searches" }),
    S("free contract management software open source", 880, 1300, 25, 1, "List of tools", 1, "notfor", "", { notForReason: "Looking for free tools" }),
    S("contract law uk", 2900, 5100, 44, 0, "Legal guide", 3, "notfor", "", { notForReason: "Other country, and legal advice" }),
  ];
  seeds.push(
    S("contract repository", 590, 1400, 24, 3, "Explainer", 2, "strong", "You already rank #3. Nothing to do.", { position: 3, url: "/features/repository" }),
    S("e-signature for contracts", 1100, 2600, 39, 3, "Explainer", 2, "strong", "You already rank #5.", { position: 5, url: "/features/e-signature" }),
  );
  let ticked = 0;
  return seeds.map((s) => {
    const topic = TOPIC_OF(s.keyword);
    const ranks = ranksFor(s.keyword, s.position ?? null, s.section);
    const gap = gapOf(ranks, s.section);
    const t = (s.section === "quick" || s.section === "new") && ticked < 8 && !NAMES_COMPETITOR(s.keyword);
    if (t) ticked++;
    return { ...s, id: uid(), ticked: t, topic, ranks, gap, why: s.section === "notfor" || s.section === "strong" ? s.why : whyFromRanks(ranks, s.why) };
  });
}

export const COMPETITORS = ["ironclad.com", "pandadoc.com", "juro.com", "contractworks.com", "spotdraft.com"];

export function demoTopics(): Topic[] {
  return [
    { id: "t-renewals", name: "Contract renewals", offering: "Renewal reminders", why: "You sell renewal reminders; buyers search how to stop missing renewals.", on: true },
    { id: "t-approvals", name: "Contract approvals", offering: "Contract management software", why: "Approval workflows are a core feature and a common pain.", on: true },
    { id: "t-cm", name: "Contract management (core)", offering: "Contract management software", why: "Your main category: what it is, how to do it, which tool.", on: true },
    { id: "t-templates", name: "Templates and clauses", offering: "Contract templates and clause library", why: "You have a clause library and 40 templates.", on: true },
    { id: "t-compare", name: "Comparisons and alternatives", offering: "Contract management software", why: "Buyers comparing tools; your competitors are named.", on: true },
    { id: "t-esign", name: "E-signature", offering: "E-signature", why: "Built-in e-signature.", on: true },
    { id: "t-redline", name: "Redlining and negotiation", offering: "—", why: "You don't sell redlining.", on: false },
  ];
}

export function TOPIC_OF(k: string): string {
  if (/renewal/.test(k)) return "t-renewals";
  if (/approval/.test(k)) return "t-approvals";
  if (/template|clause/.test(k)) return "t-templates";
  if (/alternative| vs /.test(k)) return "t-compare";
  if (/signature/.test(k)) return "t-esign";
  if (/redlin/.test(k)) return "t-redline";
  if (/certification|jobs|open source|law uk/.test(k)) return "t-none";
  return "t-cm";
}

function hash(s: string) { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h; }
/** Positions for you and each competitor (deterministic demo data). */
/** Searches that name a competitor: the page would name them too, which needs the customer's yes. */
export const NAMES_COMPETITOR = (k: string) => /ironclad|juro|pandadoc|spotdraft|contractworks/.test(k);
export const BRAND: Record<string, string> = { ironclad: "Ironclad", pandadoc: "PandaDoc", juro: "Juro", contractworks: "ContractWorks", spotdraft: "SpotDraft" };
export function ranksFor(k: string, you: number | null, section: string): Record<string, number | null> {
  const r: Record<string, number | null> = { you };
  COMPETITORS.forEach((d, i) => {
    const h = hash(k + d);
    const inTop = section === "notfor" ? h % 3 === 0 : (h + i) % 5 !== 0;
    let pos: number | null = !inTop ? null : section === "strong" && you ? you + 1 + (h % 14) : 1 + (h % 18);
    while (pos != null && Object.values(r).includes(pos)) pos += 1;
    r[d] = pos;
  });
  return r;
}
export function gapOf(ranks: Record<string, number | null>, _section: string): Gap {
  const comp = COMPETITORS.map((d) => ranks[d]).filter((x): x is number => x != null);
  if (ranks.you == null) return comp.some((x) => x <= 10) ? "missing" : "untapped";
  return comp.some((x) => x < ranks.you!) ? "weak" : "strong";
}
function whyFromRanks(ranks: Record<string, number | null>, extra: string): string {
  const ahead = COMPETITORS.filter((d) => ranks[d] != null && ranks[d]! <= 10).sort((a, b) => ranks[a]! - ranks[b]!);
  const you = ranks.you;
  const who = ahead.slice(0, 2).map((d) => `${d.split(".")[0]!.replace(/^./, (c) => c.toUpperCase())} #${ranks[d]}`).join(", ");
  if (you == null) return ahead.length ? `${ahead.length} of your competitors ${ahead.length === 1 ? "ranks" : "rank"} top 10 (${who}); you don't rank. ${extra}` : `None of your competitors rank top 10 yet: an open topic. ${extra}`;
  return `You're #${you}${ahead.length ? `; ahead of you: ${who}` : ""}. ${extra}`;
}

export const GAP_LABEL: Record<Gap, string> = { missing: "Competitors rank, you don't", weak: "You rank lower", untapped: "No one in the top 10", strong: "You're winning" };

/** The demo branch of scoreOwnKeyword (lib/search-kit.ts): a keyword scored from Fernway's made-up ranks. `k` is trimmed and lower case. */
export function scoreOwnKeywordDemo(k: string): Candidate {
  // A keyword the demo already knows keeps its numbers everywhere (QA2 regression: one search, three SV/KD pairs).
  const known = [...demoCandidates(), ...demoCompetitorOnly()].find((c) => c.keyword === k);
  if (known) { const c = scoreOwnKeywordDemoRaw(k); return { ...c, volume: known.volume, kd: known.kd, tp: Math.round(known.volume * 2.3) }; }
  return scoreOwnKeywordDemoRaw(k);
}
function scoreOwnKeywordDemoRaw(k: string): Candidate {
  const fits = /contract|renewal|clause|approval|signature|clm|vendor/.test(k);
  const len = k.split(/\s+/).length;
  // Distinct, plausible made-up numbers per keyword: a stable hash spreads them, longer searches get fewer.
  let h = 0; for (const ch of k) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
  const base = fits ? Math.max(90, 2400 - len * 300) : 160;
  const volume = Math.max(30, Math.round((base * (0.55 + (h % 90) / 100)) / 10) * 10);
  const kd = Math.min(78, Math.max(8, (fits ? 18 + len * 3 : 30) + (h % 17) - 8));
  return {
    id: uid(), keyword: k, related: [], volume, tp: Math.round(volume * 2.3), kd, bp: fits ? 2 : 0,
    bpWhy: fits ? "The product helps a lot here" : "Barely relates to what you sell", contentType: /vs|alternative/.test(k) ? "Comparison" : /how/.test(k) ? "How-to guide" : "Explainer",
    level: 3, action: "new", aiOverview: false, why: "You added this.", section: "new", ticked: true, mine: true,
    topic: TOPIC_OF(k), ranks: ranksFor(k, null, "new"), gap: gapOf(ranksFor(k, null, "new"), "new"),
  };
}

/** Start of a sentence: first letter up, acronyms and brand names cased ("Saas …" → "SaaS …"). */
const cap = (k: string) => keywordTitle(k);
/** "a contract renewal reminder" / "contract management" — for headings that read like English. */
/** A comparison page's description: what to compare and for whom, with names cased ("Ironclad alternative"). */
function comparisonMeta(keyword: string): string {
  const k = keywordCase(keyword);
  const alt = keyword.match(/^(.+?) alternatives?$/i);
  if (alt) return `Looking for ${/^[aeiou]/i.test(alt[1]!) ? "an" : "a"} ${keywordCase(alt[1]!)} alternative? What to compare before you switch: price, setup time, approvals and renewals, for small teams.`;
  if (/ vs /i.test(keyword)) return `${cap(k)}: how they compare on price, setup, approvals and renewals, and which fits a small team.`;
  return `${cap(k)}: what to compare before you choose, for small teams.`;
}
export const withArticle = (k: string) => (/^(what|how|why|best|top)\b/.test(k) || /(s|ment|ware|ing|ion|control|data|security|compliance|automation|governance)$/.test(k) || / for | vs /.test(k) ? k : `${/^[aeiou]/i.test(k) ? "an" : "a"} ${k}`);
/** "What are contract renewal reminders?" / "What is contract version control?": the verb agrees with the keyword. */
const plural = (a: string) => /[^s]s$/i.test(a.trim()) && !/(ness|is|us)$/i.test(a.trim());
const whatIs = (a: string) => (plural(a) ? `What are ${a}?` : `What is ${a}?`);
/** "is" or "are", agreeing with the keyword ("Contract renewal reminders are how…"). */
const isAre = (a: string) => (plural(a) ? "are" : "is");

/** One SERP snapshot per keyword, consistent with the ranks shown in keyword research. */
const AUTH: Record<string, number> = { "forbes.com": 94, "g2.com": 91, "capterra.com": 90, "hubspot.com": 93, "reddit.com": 91, "zapier.com": 91, "docusign.com": 90, "investopedia.com": 92, "nolo.com": 82, "monday.com": 88, "ironclad.com": 72, "pandadoc.com": 78, "juro.com": 62, "contractworks.com": 55, "spotdraft.com": 58 };
export function demoResearch(keyword: string, ranks?: Record<string, number | null>, site = "fernway.io", kind: PageKind = pageKind(keyword)): Research {
  const others = ["forbes.com", "reddit.com", "g2.com", "docusign.com", "zapier.com", "hubspot.com", "capterra.com", "investopedia.com", "nolo.com", "monday.com"];
  const placed: { d: string; pos: number }[] = [];
  Object.entries(ranks ?? {}).forEach(([d, p]) => { if (p != null && p <= 10) placed.push({ d: d === "you" ? site : d, pos: p }); });
  const taken = new Set(placed.map((x) => x.pos)); let o = 0;
  for (let pos = 1; pos <= 10; pos++) if (!taken.has(pos)) placed.push({ d: others[o++ % others.length]!, pos });
  placed.sort((a, b) => a.pos - b.pos);
  const h = (s: string) => { let x = 0; for (const c of s) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; };
  const serp = placed.slice(0, 10).map(({ d, pos }) => {
    const x = h(keyword + d);
    return {
      pos, url: d === "reddit.com" ? `https://reddit.com/r/smallbusiness/comments/${(x % 9000 + 1000).toString(36)}/${keyword.replace(/\s+/g, "_")}` : `https://${d}/${["blog", "guides", "resources", "learn", "articles"][x % 5]}/${keyword.replace(/\s+/g, "-")}`, title: [`${cap(keyword)}: a complete guide`, `${cap(keyword)} in 2026`, `The 9 best ${keywordCase(keyword.replace(/^what is |^how to /, ""))} tips`, `${cap(keyword)}, explained`, `${cap(keyword)}: what small teams need to know`, `A practical guide to ${keywordCase(keyword)}`][x % 6]!,
      authority: d === site ? 41 : (AUTH[d] ?? 50 + (x % 30)), refDomains: d === site ? 60 : 80 + (x % 1800), words: 340 + (x % 380), headings: 4 + (x % 6), faq: x % 2 === 0,
      updated: ["Sep 2026", "Jun 2026", "Aug 2026", "Mar 2025", "Jul 2026", "Oct 2026"][x % 6]!, readable: d !== "g2.com", mine: d === site,
    };
  });
  const top5 = serp.filter((x) => x.readable).slice(0, 5).map((x) => x.words).sort((a, b) => a - b);
  const A = keywordCase(withArticle(keyword));
  return {
    serp,
    wordRange: [Math.round(top5[0]! / 100) * 100, Math.round(top5[top5.length - 1]! / 100) * 100],
    headings: kind !== "renewal" && kind !== "feature" ? SERP_HEADINGS[kind].map((h, i) => ({ h, share: Math.max(2, 9 - i) })) : [
      { h: whatIs(A), share: 9 }, { h: "Why it matters", share: 7 }, { h: "Step by step: how to set it up", share: 7 },
      { h: "Tools that help", share: 6 }, { h: "Common mistakes", share: 5 }, { h: "FAQ", share: 5 }, { h: "Templates and examples", share: 3 },
    ],
    terms: kind !== "renewal" && kind !== "feature" ? [keyword, ...KIND_TERMS[kind]].map((term, i) => ({ term, min: i ? 2 : 6, max: i ? 6 : 12 })) : [
      { term: keyword, min: 6, max: 12 }, { term: "renewal date", min: 3, max: 8 }, { term: "contract repository", min: 2, max: 5 },
      { term: "approval", min: 4, max: 10 }, { term: "e-signature", min: 2, max: 6 }, { term: "auto-renewal", min: 2, max: 5 },
      { term: "notice period", min: 1, max: 4 }, { term: "stakeholders", min: 2, max: 5 },
    ],
    questions: kind !== "renewal" && kind !== "feature" ? SERP_QUESTIONS(kind, keyword) : [whatIs(A), `How do you set up ${A}?`, "Who should own each contract?", "Can I do this in a spreadsheet?", "What happens if a contract auto-renews?"],
    entities: ["DocuSign", "Ironclad", "Google Sheets", "Salesforce", "SOC 2"],
    contentType: KIND_TYPE[kind],
    aiOverview: { present: true, text: kind !== "renewal" && kind !== "feature" ? KIND_OVERVIEW(kind, keyword) : `${cap(A)} means tracking each contract's key dates and owners so nothing renews or expires by surprise. Most guides suggest a central repository, reminders 30–90 days ahead, and a named owner per contract.`, cited: serp.slice(0, 3).map((x) => x.url.split("/")[2]!) },
    aiAnswers: kind === "product" ? [
      { engine: "ChatGPT", says: "Recommends Ironclad and Juro for small businesses, with PandaDoc for e-signature.", cited: ["ironclad.com", "juro.com"] },
    ] : kind === "comparison" ? [
      { engine: "ChatGPT", says: "Compares features and pricing, and suggests a shortlist by team size.", cited: ["g2.com", "capterra.com"] },
    ] : [
      { engine: "ChatGPT", says: `Explains ${keywordCase(keyword)} in steps and suggests a shared calendar or a contract tool.`, cited: [serp[0]!.url.split("/")[2]!, "hubspot.com"] },
    ],
  };
}

const named = (proof: ProofItem[]) => proof.find((p) => p.type === "case study" || p.type === "number");

function renewalOutline(keyword: string, proof: ProofItem[]): Outline {
  const A = keywordCase(withArticle(keyword));
  const ex = named(proof);
  const who = ex?.fact.match(/^([A-Z][a-z]+)/)?.[1];
  const title = `${cap(keyword)}: how small teams do it without a legal department`;
  const angle = ex ? `Most top pages are general guides. Ours is the version for a 50-person company with no lawyer, backed by your own result: ${ex.fact}` : "Most top pages are general guides. Ours is the plain version for a 50-person company with no lawyer: the steps, the reminders and the mistakes to avoid.";
  return {
    angle,
    angles: [angle, "The setup, step by step: the repository, the reminders and the owners.", "The spreadsheet vs software question, answered honestly: when a spreadsheet is enough and when it starts costing you."],
    titles: [title, `${cap(keyword)} for small teams (2026 guide)`, `How to set up ${A}, step by step`, `${cap(keyword)}: the no-lawyer guide`, `The simple way to handle ${keywordCase(keyword)}`, `A practical guide to ${keywordCase(keyword)}`, `${cap(keyword)}, step by step`, `${cap(keyword)}: tools, steps and templates`],
    title,
    meta: `How small teams handle ${A} without a legal department: the steps, the reminders that work, and the mistakes to avoid.`,
    sections: [
      { h: whatIs(A), tag: "everyone", question: whatIs(A), terms: [keyword, "renewal date"], block: "definition" },
      { h: "Why small teams get it wrong", tag: "gap", question: "Why do small companies miss renewals?", terms: ["auto-renewal", "notice period"], block: "paragraph" },
      { h: "How to set it up, step by step", tag: "everyone", question: `How do you set up ${A}?`, terms: ["contract repository", "approval"], block: "steps" },
      { h: "Spreadsheet or software?", tag: "gap", question: "Can I do this in a spreadsheet?", terms: ["contract repository"], block: "table" },
      { h: who ? `What ${who} did` : "What it looks like in practice", tag: ex ? "ours" : "needs", question: "Does it actually work?", proofId: ex?.id, terms: ["stakeholders"], block: "paragraph" },
      { h: "FAQ", tag: "everyone", question: "Common questions", terms: ["e-signature"], block: "faq" },
    ],
    linksOut: [
      { url: "/guides/contract-management-best-practices", anchor: "contract management best practices" },
      { url: "/features/renewals", anchor: "renewal reminders" },
      { url: "/templates", anchor: "contract templates" },
    ],
    linksIn: [
      { url: "/blog/contract-checklist", sentence: `Before you sign, note the renewal date. Here's how to set up a [${keyword}].`, accepted: true },
      { url: "/features/renewals", sentence: `New to this? Read our guide to [${keywordCase(keyword)}].`, accepted: true },
      { url: "/blog/saas-contracts", sentence: `SaaS contracts auto-renew more than any other kind, so [${keyword}] matters most here.`, accepted: true },
    ],
    schema: "Article + FAQPage",
    target: 2200,
  };
}

/** The first draft. Three deliberate required problems (an invented product fact, an unsourced number, a near-copy)
 *  and two suggested ones. Customer evidence only ever comes from the person's own examples; without any, a
 *  placeholder and a required check stand in. */
function renewalDraft(keyword: string, title: string, proof: ProofItem[]): { blocks: Block[]; flags: Flag[] } {
  const K = keyword; const A = keywordCase(withArticle(K));
  const ex = named(proof); const video = proof.find((p) => p.type === "video");
  const who = ex?.fact.match(/^([A-Z][a-z]+)/)?.[1];
  const b = (kind: Block["kind"], text: string): Block => ({ id: uid(), kind, text });
  const blocks: Block[] = [
    b("h1", title),
    b("p", `${cap(A)} ${isAre(A)} how you make sure no contract renews, expires or slips past a notice period without someone deciding first. For a small team, that means one place for every contract, a reminder 90, 60 and 30 days before each renewal date, and one named owner per contract.`),
    b("h2", whatIs(A)),
    b("p", `It's the habit, and the tool, that keeps contract dates in front of the people who need them. Most teams start with a spreadsheet and a calendar. That works until the third person joins the process.`),
    b("h2", "Why small teams get it wrong"),
    b("p", `Small teams usually lose track because contracts live in inboxes and shared drives, so nobody sees a renewal date coming until it has passed.`),
    b("h2", "How to set it up, step by step"),
    b("list", "1. Put every signed contract in one repository.\n2. Add the renewal date and the notice period to each.\n3. Name one owner per contract.\n4. Turn on reminders 90, 60 and 30 days ahead.\n5. Send each renewal to the right person for approval."),
    b("p", `Fernway sends renewal reminders 90, 60 and 30 days before a contract renews, and approval workflows route it to the right person.`),
    b("h2", "Spreadsheet or software?"),
    b("table", "| | Spreadsheet | Software |\n|---|---|---|\n| Reminders | Manual | Automatic |\n| One place for every contract | No | Yes |\n| Routes approvals | No | Yes |"),
    b("p", `${cap(A)} is the process of managing a contract from execution through performance and renewal or expiration, in order to maximize operational and financial performance while reducing risk.`),
    b("h2", who ? `What ${who} did` : "What it looks like in practice"),
    ...(video ? [b("video", video.fact)] : []),
    b("p", ex ? ex.fact : PLACEHOLDER),
    b("h2", "FAQ"),
    b("faq", `Q: Can I track contract renewals in a spreadsheet?\nA: Yes, while one person owns every contract. Once several people share them, a spreadsheet stops reminding anyone.\n\nQ: How far ahead should reminders go out?\nA: Fernway sends reminders 90, 60 and 30 days before each renewal, so there's time to give notice.`),
  ];
  const find = (pred: (x: Block) => boolean) => blocks.find(pred)!.id;
  const story = find((x) => x.text.startsWith(ex ? ex.fact : PLACEHOLDER));
  const flags: Flag[] = [
    { id: uid(), level: "red", blockId: find((x) => x.text.includes("90, 60 and 30 days before a contract renews, and approval")), kind: "Product fact", text: "Fernway doesn't negotiate contracts (your product facts say so).", fix: "Fernway sends renewal reminders 90, 60 and 30 days before a contract renews, and approval workflows route it to the right person.", state: "fixed", auto: true, was: "Fernway's AI negotiates better renewal terms for you automatically, so your team never has to chase a vendor again." },
    { id: uid(), level: "red", blockId: find((x) => x.text.includes("inboxes and shared drives")), kind: "No source", text: "“12 hours a week” has no source.", fix: "Small teams usually lose track because contracts live in inboxes and shared drives, so nobody sees a renewal date coming until it has passed.", state: "fixed", auto: true, was: "On average, teams save 12 hours a week once they move contracts into one place." },
    { id: uid(), level: "red", blockId: find((x) => x.text.includes("in order to maximize operational")), kind: "Too close to a competitor", text: "91% the same as a sentence on ironclad.com.", fix: "In plain words: someone always knows when each contract renews, and decides in time whether to keep it.", state: "open" },
    ...(ex ? [] : [{ id: uid(), level: "red" as const, blockId: story, kind: "Customer result needed", text: "This section needs a real customer result. We never make one up.", fix: "", state: "open" as const }]),
    { id: uid(), level: "amber", blockId: find((x) => x.text.startsWith("It's the habit")), kind: "Missing term", text: "“contract repository” used 0 times (top pages: 2–5).", fix: "It's the habit, and the tool, that keeps contract dates in front of the people who need them. Most teams start with a spreadsheet and a calendar; a contract repository takes over when the third person joins.", state: "open" },
  ];
  return { blocks, flags };
}

export const KIND_TYPE: Record<PageKind, string> = { renewal: "How-to guide", feature: "Feature page", product: "Product page", comparison: "Comparison", guide: "How-to guide", explainer: "Explainer" };

type Sec = { h: string; tag: "everyone" | "gap" | "ours" | "needs"; question: string; terms: string[]; block: string; body: { kind: Block["kind"]; text: string }[] };
const F = "Fernway";
function sections(kind: PageKind, k: string): Sec[] {
  const A = keywordCase(withArticle(k));
  const results: Sec = { h: "What it looks like in practice", tag: "ours", question: "Does it actually work?", terms: [], block: "paragraph", body: [] };
  const faq = (pairs: [string, string][]): Sec => ({ h: "FAQ", tag: "everyone", question: "Common questions", terms: [], block: "faq", body: [{ kind: "faq", text: pairs.map(([q, a]) => `Q: ${q}\nA: ${a}`).join("\n\n") }] });
  if (kind === "feature") return [
    { h: `Renewal reminders in ${F}`, tag: "everyone", question: whatIs(A), terms: [k, "renewal date"], block: "definition", body: [
      { kind: "p", text: `${F} sends renewal reminders 90, 60 and 30 days before a contract renews.` }] },
    { h: "How it works", tag: "everyone", question: `How do you set up ${A}?`, terms: ["contract repository", "approval"], block: "steps", body: [{ kind: "list", text: "1. Upload your signed contracts into one searchable place.\n2. Add each contract's renewal date.\n3. Reminders go out 90, 60 and 30 days ahead.\n4. Approval workflows route the renewal to the right person." }] },
    { h: "Why small teams miss renewals", tag: "gap", question: "Why do small companies miss renewals?", terms: ["auto-renewal", "notice period"], block: "paragraph", body: [{ kind: "p", text: "Contracts live in inboxes and shared drives, so nobody sees a renewal date coming until it has passed." }] },
    { h: "Spreadsheet or software?", tag: "gap", question: "Can I do this in a spreadsheet?", terms: ["contract repository"], block: "table", body: [{ kind: "table", text: "| | Spreadsheet | Fernway |\n|---|---|---|\n| Reminders | Manual | 90, 60 and 30 days ahead |\n| One place for every contract | No | Yes |\n| Routes approvals | No | Yes |" }] },
    results,
    faq([["Can I track contract renewals in a spreadsheet?", "Yes, while one person owns every contract. Once several people share them, a spreadsheet stops reminding anyone."], ["How far ahead do reminders go out?", "90, 60 and 30 days before each renewal."]]),
  ];
  if (kind === "product") return [
    { h: `What ${F} does`, tag: "everyone", question: `What is ${F}?`, terms: [k], block: "list", body: [
      { kind: "p", text: `${F} is contract management software for teams without a full legal department.` },
      { kind: "list", text: "1. Stores every contract in one searchable place.\n2. Sends renewal reminders 90, 60 and 30 days before a contract renews.\n3. Has a clause library and 40 templates.\n4. Has built-in e-signature.\n5. Approval workflows route a contract to the right person." }] },
    { h: "Who it's for", tag: "gap", question: "Is it right for a small business?", terms: ["operations"], block: "paragraph", body: [{ kind: "p", text: "Operations and legal leads at 10–200 person companies who handle contracts without a full legal team." }] },
    { h: "How it works", tag: "everyone", question: "How does it work?", terms: ["contract repository", "approval"], block: "steps", body: [{ kind: "list", text: "1. Upload your signed contracts into one repository.\n2. Start new ones from a template or the clause library.\n3. Send each one for approval and e-signature.\n4. Get reminders before each renewal." }] },
    { h: "What it doesn't do", tag: "gap", question: "Does it give legal advice?", terms: [], block: "paragraph", body: [{ kind: "p", text: `${F} doesn't negotiate contracts or give legal advice. It keeps your contracts, dates and approvals in order.` }] },
    results,
    faq([["Is it built for small businesses?", "Yes: it's made for teams without a full legal department."], ["Can we sign contracts in it?", "Yes, e-signature is built in."]]),
  ];
  const subj = k.replace(/^what is (an? )?|^how to /, "").replace(/ best practices$/, "");
  const names = (k.match(/ironclad|juro|pandadoc|spotdraft|contractworks/g) ?? []).map(cap);
  if (kind === "comparison") return [
    { h: "The short answer", tag: "everyone", question: names.length > 1 ? `${names[0]} or ${names[1]}?` : `What's a good ${names[0] ?? "alternative"} alternative?`, terms: [k], block: "definition", body: [{ kind: "p", text: names.length > 1 ? `If you're choosing between ${names[0]} and ${names[1]}, compare how each handles the work your team does every week: storing contracts, getting approvals, signing and renewals.` : `If you're looking for ${names[0] ? `an ${names[0]} alternative` : "an alternative"}, start with the work your team does every week: storing contracts, getting approvals, signing and renewals.` }] },
    { h: "What to compare", tag: "everyone", question: "What matters most?", terms: ["e-signature", "approval"], block: "table", body: [{ kind: "table", text: "| What to check | Why it matters |\n|---|---|\n| One searchable place for every contract | You find a contract without asking around |\n| Renewal reminders | Nothing renews by surprise |\n| Approval workflows | The right person signs off |\n| Built-in e-signature | No second tool to pay for |" }] },
    { h: `Where ${F} fits`, tag: "ours", question: `Is ${F} an option?`, terms: [], block: "paragraph", body: [{ kind: "p", text: `${F} covers all four: one searchable place for every contract, renewal reminders 90, 60 and 30 days ahead, approval workflows and built-in e-signature. It doesn't give legal advice.` }] },
    results,
    faq([["Should a small team pick an enterprise tool?", "Only if you need what it adds; check the four points above first."]]),
  ];
  if (kind === "guide") {
    const def = /store/.test(k) ? "Storing contracts well means every signed contract sits in one searchable place, with its key dates and an owner." : /best practices/.test(k) ? "Contract management best practices are the habits that keep contracts easy to find, approved by the right people and renewed on purpose." : "A contract approval workflow is the set route a contract takes before it's signed: who checks it, in what order, and who signs.";
    const steps = /store/.test(k) ? "1. Gather every signed contract into one place.\n2. Name each file the same way: party, type, date.\n3. Add the renewal date and an owner to each.\n4. Give access by role, not by forwarding files." : /best practices/.test(k) ? "1. Keep every contract in one place.\n2. Start from approved templates.\n3. Route each contract to the right approver.\n4. Set reminders before each renewal." : "1. List the kinds of contracts you sign.\n2. Decide who approves each kind.\n3. Send each contract to that person before it's signed.\n4. Sign it and keep the signed copy with the rest.";
    return [
      { h: /best practices/.test(k) ? "What good looks like" : /store/.test(k) ? "What storing contracts well means" : "What a contract approval workflow is", tag: "everyone", question: /store/.test(k) ? "Where should contracts be stored?" : /best practices/.test(k) ? "What are contract management best practices?" : "What is a contract approval workflow?", terms: [k], block: "definition", body: [{ kind: "p", text: def }] },
      { h: "Why it goes wrong", tag: "gap", question: "Why do small teams struggle with it?", terms: [], block: "paragraph", body: [{ kind: "p", text: "Contracts live in inboxes and shared drives, and nobody is sure who owns what." }] },
      { h: "Step by step", tag: "everyone", question: /store/.test(k) ? "How do you organize contracts?" : "How do you set it up?", terms: ["contract repository", "approval"], block: "steps", body: [{ kind: "list", text: steps }] },
      { h: "Common mistakes", tag: "gap", question: "What should you avoid?", terms: [], block: "paragraph", body: [{ kind: "p", text: /store/.test(k) ? "Keeping signed copies in personal folders, and saving three versions with no way to tell which was signed." : "Letting approvals happen over email, and keeping signed copies in personal folders." }] },
      results,
      faq([["Do I need software for this?", "Not at first. Once several people share contracts, one place and a set route save the chasing."]]),
    ];
  }
  const isWording = /clause|template/.test(k);
  // The contract wording only for contract searches ("Vendor risk assessment is how a team drafts, approves,
  // signs and keeps its contracts").
  const contractish = /contract|clm|agreement|clause|renewal|signature|nda|legal/.test(k);
  const def = isWording ? `${cap(withArticle(subj))} is ready-made wording your team reuses instead of writing each contract from scratch.` : /lifecycle/.test(k) ? "Contract lifecycle management (CLM) is managing each contract from the first draft through approval, signature, storage and renewal." : contractish ? `${cap(subj)} ${isAre(subj)} how a team drafts, approves, signs and keeps its contracts.`
    : `${cap(subj)} is a repeatable way to handle ${subj.split(" ").slice(-2).join(" ")}: who owns it, what gets checked, and when it's looked at again.`;
  return [
    { h: /^what is/.test(k) ? `${cap(k)}?` : whatIs(keywordCase(withArticle(subj))), tag: "everyone", question: /^what is/.test(k) ? `${cap(k)}?` : whatIs(keywordCase(withArticle(subj))), terms: [k], block: "definition", body: [{ kind: "p", text: def }] },
    { h: "How it works", tag: "everyone", question: "How does it work?", terms: [], block: "paragraph", body: [{ kind: "p", text: isWording ? "You start from approved wording, change only what's specific to the deal, and keep every version in one place." : contractish ? "Each contract moves through the same stages: drafted, approved, signed, stored, and reviewed before it renews." : "It runs the same way each time: gather what you need, check it against a clear standard, decide, and write down the outcome so the next review starts from it." }] },
    { h: "Why it matters", tag: "gap", question: "Why does it matter?", terms: [], block: "paragraph", body: [{ kind: "p", text: isWording ? "Fewer surprises at signing, because everyone starts from wording that's already been checked." : contractish ? "Contracts stop going missing between stages, and renewals stop happening by default." : "Decisions stop depending on who happens to be around, and nothing slips between steps." }] },
    { h: `How ${F} helps`, tag: "ours", question: `Does ${F} do this?`, terms: [], block: "paragraph", body: [{ kind: "p", text: isWording ? `${F} has a clause library and 40 templates, and approval workflows route each contract to the right person.` : `${F} stores every contract in one searchable place, routes it for approval, has built-in e-signature and sends renewal reminders 90, 60 and 30 days ahead.` }] },
    results,
    faq([[isWording ? "Is it legal advice?" : "Is CLM only for big companies?", isWording ? "No. It's reusable wording; check anything unusual with a lawyer." : "No. A small team needs the same stages, just with fewer people."]]),
  ];
}

export function demoOutline(keyword: string, proof: ProofItem[], kind: PageKind = pageKind(keyword)): Outline {
  if (kind === "renewal") return renewalOutline(keyword, proof);
  const A = keywordCase(withArticle(keyword)); const ex = named(proof);
  const secs = sections(kind, keyword);
  const K = keywordTitle(keyword).replace(/\b(ironclad|juro|pandadoc|spotdraft|contractworks)\b/g, (m) => cap(m));
  const title = kind === "feature" ? `${K}s 90, 60 and 30 days ahead: ${F}` : kind === "product" ? `${F}: ${keyword}` : kind === "comparison" ? `${K}: what to compare before you choose` : kind === "guide" ? `${K}: a simple guide for small teams` : /^what is/.test(keyword) ? `${K}? A plain guide for small teams` : plural(keyword) ? `${K}: what they are and how to use them` : `${K}: what it is and how to use it`;
  const angle = `Most top pages are general guides. Ours is written for a 50-person company with no lawyer${ex ? `, backed by your own result: ${ex.fact}` : "."}`;
  return {
    angle, angles: [angle, "Short and practical: the steps and nothing else."], titles: [title, `${cap(keyword)} for small teams`, `${cap(keyword)}, explained`], title,
    meta: kind === "feature" ? `${F} sends renewal reminders 90, 60 and 30 days before a contract renews, with approval workflows and e-signature built in.` : kind === "product" ? `${F} is contract management software for small teams: one place for every contract, renewal reminders, approvals and e-signature.` : kind === "comparison" ? comparisonMeta(keyword)
      : `${cap(A)} for small teams without a legal department: what ${plural(keyword) ? "they are" : "it is"}, what to check and how to start.`,
    sections: [...secs, ...(kind === "product" ? [{ h: "Pricing", tag: "needs" as const, question: "How much does it cost?", terms: [], block: "skip", note: "Not in your product facts, so we leave it out. To include it, add your pricing to the product facts in Settings." }] : [])].map((x) => ({ h: x.h, tag: x.h.startsWith("What it looks") && !ex ? "needs" : x.tag, ...("note" in x ? { note: x.note } : {}), question: x.question, terms: x.terms, block: x.block, ...(x.tag === "ours" && x.h.startsWith("What it looks") ? { proofId: ex?.id } : {}) })) as Outline["sections"],
    linksOut: kind === "product" ? [] : [{ url: "/templates", anchor: "contract templates" }, { url: "/features/repository", anchor: "contract repository" }].filter((l) => !keyword.includes(l.anchor)),
    linksIn: [{ url: "/blog/contract-checklist", sentence: kind === "product" || kind === "feature" ? `When you're ready for a tool, see [${keywordCase(keyword)}] for a team like yours.` : `New to this? Read our guide to [${keywordCase(keyword)}].`, accepted: true }],
    schema: "Article + FAQPage", target: 1800,
  };
}

const MORE = [
  "Start small: one owner, one shared place to keep it, and a date when it's looked at again. Write the steps down once, so a new teammate can follow them without asking, and keep the list short enough that people actually use it. Most teams find the first version takes an afternoon; keeping it up takes minutes a week.",
  "The hard part is rarely the first time; it's the fifth, when the person who set it up is on holiday. Give each step a named owner and a backup, keep the record where the whole team can see it, and set a reminder for the next review before you close this one.",
  "Measure one thing that tells you it's working, such as how many items were reviewed on time this month, and check it each month. When a step keeps getting skipped, that's a sign it's in the wrong place or owned by the wrong person, not that people don't care.",
  "Keep a short note of what changed and why each time. Six months on, that note answers most questions faster than anyone's memory, and it shows a new teammate how decisions were made, not just what they were.",
  "Tools help once the steps are clear, not before. If a spreadsheet and a calendar reminder cover it for now, use them; move to software when several people share the work and the hand-offs start to slip.",
];

export function demoDraft(keyword: string, title: string, proof: ProofItem[], kind: PageKind = pageKind(keyword)): { blocks: Block[]; flags: Flag[] } {
  if (kind === "renewal") return renewalDraft(keyword, title, proof);
  const ex = named(proof); const video = proof.find((p) => p.type === "video");
  const b = (k: Block["kind"], text: string): Block => ({ id: uid(), kind: k, text });
  const blocks: Block[] = [b("h1", title)];
  const flags: Flag[] = [];
  sections(kind, keyword).forEach((sec, i) => {
    blocks.push(b("h2", sec.h));
    if (sec.h.startsWith("What it looks like")) { if (video) blocks.push(b("video", video.fact)); const st = b("p", ex ? ex.fact : PLACEHOLDER); blocks.push(st); if (!ex) flags.push({ id: uid(), level: "red", blockId: st.id, kind: "Customer result needed", text: "This section needs a real customer result. We never make one up.", fix: "", state: "open" }); return; }
    sec.body.forEach((x) => blocks.push(b(x.kind, x.text)));
    // A second paragraph per section, so a demo draft is the length of the demo's top pages.
    if (!/^FAQ$|^What it looks like/.test(sec.h)) blocks.push(b("p", MORE[(i + keyword.length) % MORE.length]!));
    // Your AI's own checks caught these before the draft reached you: the draft has the fix, Checks lists what changed.
    if (i === 0) { const at = blocks.at(-1)!; flags.push({ id: uid(), level: "red", blockId: at.id, kind: "Product fact", text: `${F} doesn't negotiate contracts (your product facts say so).`, fix: kind === "product" ? "E-signature is built in, so there's no second tool for signing." : kind === "feature" ? "It works alongside the clause library, templates and built-in e-signature." : "Approval workflows route a contract to the right person, so the right people see it before it's signed.", state: "fixed", auto: true, was: `${F}'s AI negotiates better terms for you automatically.` }); }
    if (i === 1) { const at = blocks.at(-1)!; flags.push({ id: uid(), level: "red", blockId: at.id, kind: "No source", text: "“12 hours a week” has no source.", fix: kind === "product" || kind === "feature" ? "If your contracts live in inboxes and shared drives today, it's built for you." : "Teams spend less time chasing contracts once there's one place and one route for each.", state: "fixed", auto: true, was: "Teams save 12 hours a week once they do this." }); }
  });
  return { blocks, flags };
}


const SERP_HEADINGS: Record<Exclude<PageKind, "renewal" | "feature">, string[]> = {
  product: ["What is contract management software?", "Key features to look for", "Best tools for small businesses", "Pricing", "How to choose", "FAQ"],
  comparison: ["Overview", "Features compared", "Pricing", "Pros and cons", "Which is best for you", "FAQ"],
  guide: ["What it is", "Why it matters", "Step by step", "Common mistakes", "Tools that help", "FAQ"],
  explainer: ["Definition", "How it works", "Benefits", "Examples", "FAQ"],
};
const KIND_TERMS: Record<Exclude<PageKind, "renewal" | "feature">, string[]> = {
  product: ["contract repository", "e-signature", "approval workflow", "templates", "renewal reminders"],
  comparison: ["features", "pricing", "e-signature", "approval workflow"],
  guide: ["contract repository", "approval", "owner", "signed copy"],
  explainer: ["templates", "approval", "e-signature", "repository"],
};
function SERP_QUESTIONS(kind: PageKind, k: string): string[] {
  if (kind === "product") return [`What is the best ${keywordCase(k)}?`, "What features matter most?", "How much does it cost?", "Do small businesses need contract software?"];
  if (kind === "comparison") return [`Which is better: ${k.replace(/ alternative$/, "")} or something else?`, "How do they differ on features?", "Which is easier for a small team?"];
  if (kind === "guide") return [/store/.test(k) ? "Where should contracts be stored?" : `What are the steps?`, "Who should be involved?", "What are common mistakes?"];
  return [/^what is/.test(k) ? `${cap(k)}?` : whatIs(keywordCase(withArticle(k))), "How does it work?", "What are the benefits?"];
}
function KIND_OVERVIEW(kind: PageKind, k: string): string {
  if (kind === "product") return `For ${k}, most answers recommend a tool with one place for every contract, templates, approvals and e-signature, at a price that suits a small team.`;
  if (kind === "comparison") return `Answers for “${k}” compare features, pricing and ease of setup, and suggest picking based on team size.`;
  if (kind === "guide") return `Answers for “${k}” suggest one place for contracts, a clear owner and a set route for approvals.`;
  return `${cap(k.replace(/^what is /, ""))} is usually described as a set process or library a team reuses to handle contracts consistently.`;
}

/** Weekly checks after publishing. An improved page starts from its old position and wobbles before climbing. */
export function demoWeeks(baseline: number | null, monthly = 1000): WeekResult[] {
  const wk = monthly / 4.3; const ctr = (pos: number | null) => (!pos ? 0 : pos <= 3 ? 0.2 : pos <= 10 ? 0.05 : 0.01);
  const row = (week: string, position: number | null, share: number) => { const impressions = Math.round(wk * share); return { week, position, impressions, clicks: Math.round(impressions * ctr(position)) }; };
  if (baseline) {
    const b = baseline;
    return [row("Week 1", b + 3, 0.25), row("Week 2", Math.max(1, b - 2), 0.45), row("Week 3", Math.max(1, b - 5), 0.7), row("Week 4", Math.max(1, b - 7), 0.85)];
  }
  return [row("Week 1", null, 0.03), row("Week 2", 24, 0.12), row("Week 3", 15, 0.3), row("Week 4", 9, 0.6)];
}

/** AI citations for every tracked question (site-wide). `page` = whether the cited URL is this page. */
export function demoAi(promptIds: string[]): AiResult[] {
  const who = ["ironclad.com", "juro.com", "pandadoc.com", "reddit.com"];
  const out: AiResult[] = [];
  promptIds.forEach((p, i) => ENGINES.forEach((e, j) => out.push({ promptId: p, engine: e, cited: (i + j) % 4 === 0 ? 2 : (i * j) % 3 === 1 ? 1 : 0, who: who[(i + j) % 4]! })));
  return out;
}

/** What the agent does with one note (demo stand-in for their Claude working through the notes). */
export function replyToNote(text: string): { status: "changed" | "differently" | "declined" | "needs"; reply: string; rule: boolean } {
  const t = text.toLowerCase();
  const rule = /\b(never|always|don'?t ever|we don'?t|not us)\b/.test(t);
  if (/\?|which|what number|who\b/.test(t)) return { status: "needs", reply: "I need one detail from you to do this right. Reply here with it and I'll rewrite that part.", rule };
  if (/remove|delete|cut|drop/.test(t) && /faq|question|step/.test(t)) return { status: "declined", reply: "Left it in: all of the top 10 answer this. Taking it out may cost the ranking. Remove anyway?", rule };
  const short = /shorter|shorten|tighter|trim/.test(t), example = /\bexample|worked|for instance|\d+\s*\/\s*\d+/.test(t);
  if (short && example) return { status: "changed", reply: "Shortened it and added a worked example. The changed part is in green.", rule };
  if (short) return { status: "changed", reply: "Shortened it by about a third, keeping what searchers expect. The changed part is in green.", rule };
  if (example) return { status: "changed", reply: "Added a worked example. The changed part is in green.", rule };
  return { status: "changed", reply: "Done: rewritten as you asked. The changed part is in green.", rule };
}

/** Searches your competitors win that aren't in your map yet (from their top pages). */
export function demoCompetitorOnly(): { keyword: string; volume: number; kd: number; topic: string; who: string; pos: number; fit: 0 | 1 | 2 | 3 }[] {
  return [
    { keyword: "contract lifecycle management software", volume: 2900, kd: 46, topic: "t-cm", who: "ironclad.com", pos: 1, fit: 3 },
    { keyword: "vendor contract management", volume: 880, kd: 21, topic: "t-cm", who: "contractworks.com", pos: 3, fit: 3 },
    { keyword: "contract expiration tracking", volume: 390, kd: 14, topic: "t-renewals", who: "spotdraft.com", pos: 2, fit: 3 },
    { keyword: "nda template", volume: 12100, kd: 52, topic: "t-templates", who: "pandadoc.com", pos: 2, fit: 1 },
    { keyword: "sales contract approval", volume: 260, kd: 12, topic: "t-approvals", who: "juro.com", pos: 4, fit: 2 },
  ];
}

/** Facts the top pages and AI answers state about the topic (general statements, never claims about the customer's product). */
export function demoFacts(keyword: string, kind: PageKind): { id: string; text: string; source: string; keys: string[] }[] {
  const F = (id: string, text: string, source: string, keys: string[]) => ({ id, text, source, keys });
  if (kind === "renewal" || kind === "feature") return [
    F("f1", "Many contracts renew automatically unless someone gives notice in time.", "forbes.com · ChatGPT", ["renew automatically"]),
    F("f2", "The notice period, not the renewal date, is the real deadline.", "contractworks.com · AI Overview", ["notice period", "deadline"]),
    F("f3", "Reminders work best at 90, 60 and 30 days before the renewal.", "AI Overview", ["90", "60", "30"]),
    F("f4", "Each contract needs one named owner who decides whether to renew.", "zapier.com · ChatGPT", ["owner"]),
  ];
  if (kind === "product") return [
    F("f1", "Small teams usually outgrow spreadsheets once several people share contracts.", "g2.com · ChatGPT", ["spreadsheet"]),
    F("f2", "Buyers compare search, templates, approvals and e-signature first.", "capterra.com · AI Overview", ["search", "templates", "e-signature"]),
    F("f3", "Built-in e-signature saves paying for a second tool.", "Gemini", ["e-signature", "second tool"]),
  ];
  if (kind === "comparison") return [
    F("f1", "Team size is the first thing to weigh when choosing a contract tool.", "g2.com · ChatGPT", ["team size"]),
    F("f2", "Setup time differs a lot between enterprise and small-team tools.", "capterra.com", ["setup"]),
  ];
  if (kind === "guide") return [
    F("f1", "Approvals over email are the most common reason contracts get lost.", "hubspot.com · AI Overview", ["email"]),
    F("f2", "A signed copy should live in one shared place, not a personal folder.", "zapier.com", ["signed copy"]),
    F("f3", "Naming files the same way makes contracts searchable.", "AI Overview", ["naming"]),
  ];
  return [
    F("f1", `${keyword.replace(/^what is /, "").replace(/^./, (c) => c.toUpperCase())} covers drafting, approval, signature, storage and renewal.`, "AI Overview", ["drafting", "renewal"]),
    F("f2", "Reusing approved wording cuts review time.", "ChatGPT", ["approved wording"]),
  ];
}
/** Monthly searches for a question (People also ask). */
export function questionVolume(q: string): number { let x = 0; for (const c of q) x = (x * 31 + c.charCodeAt(0)) >>> 0; return [50, 90, 140, 210, 320, 480, 720][x % 7]!; }
/** How Claude works a missing term into a section when you press "Optimize with Claude": plain advice, no product claims. */
export const TERM_SENTENCE: Record<string, string> = {
  "renewal date": "Note the renewal date on every contract.",
  "contract repository": "Keep them in a contract repository so everyone works from the same copy.",
  "approval": "Send each one for approval before it's signed.",
  "e-signature": "Sign with e-signature so the signed copy lands with the rest.",
  "auto-renewal": "Watch for auto-renewal clauses: they renew the contract unless someone acts.",
  "notice period": "Check the notice period too: that's the real deadline.",
  "stakeholders": "Tell the stakeholders who depend on the contract before it renews.",
  "approval workflow": "An approval workflow sends each contract to the right person.",
  "templates": "Start new contracts from templates instead of old emails.",
  "renewal reminders": "Renewal reminders give you time to decide.",
  "owner": "Give every contract one owner.",
  "signed copy": "Keep the signed copy with the rest.",
  "features": "Compare features against the work you do every week.",
  "pricing": "Check pricing against your team size.",
  "repository": "One repository means one place to search.",
};

/** The pages already on the site, as the Content Audit reads them (Search Console + a crawl + the top 10 for each page's main keyword). */
export function demoSitePages(): SitePage[] {
  const P = (url: string, title: string, keyword: string, volume: number, position: number | null, impressions: number, words: number, wordRange: [number, number], headings: number, headingRange: [number, number], images: number, imageRange: [number, number], score: number, topAvg: number, missing: [string, number, number, number][], links: [string, string, string][], titleLength: number, metaLength: number, lcp: number, updated: string): SitePage => {
    const ctr = !position ? 0 : position <= 3 ? 0.18 : position <= 10 ? 0.04 : position <= 20 ? 0.008 : 0.002;
    return { url, title, keyword, volume, position, impressions, clicks: Math.round(impressions * ctr), words, wordRange, headings, headingRange, images, imageRange, score, topAvg,
      missingTerms: missing.map(([term, used, min, max]) => ({ term, used, min, max })), linkIdeas: links.map(([from, sentence, anchor]) => ({ from, sentence, anchor })), titleLength, metaLength, lcp, updated };
  };
  return [
    P("/", "Fernway | Contract management", "contract management software for small business", 1300, 14, 4100, 620, [1700, 2000], 4, [6, 9], 2, [4, 8], 48, 76, [["contract repository", 0, 2, 6], ["approval workflow", 0, 2, 5], ["e-signature", 1, 2, 6], ["templates", 1, 2, 6]], [["/blog/contract-checklist", "Once you have more than a handful of contracts, use contract management software built for small teams.", "contract management software"]], 31, 0, 3.4, "Jan 2025"),
    P("/features/renewals", "Renewal reminders | Fernway", "contract renewal reminder", 720, 11, 2300, 480, [2000, 2900], 3, [6, 9], 1, [3, 6], 41, 72, [["renewal date", 1, 3, 8], ["notice period", 0, 1, 4], ["auto-renewal", 0, 2, 5]], [["/blog/saas-contracts", "SaaS contracts auto-renew quietly, so set a contract renewal reminder for each one.", "contract renewal reminder"]], 27, 96, 2.1, "Mar 2025"),
    P("/features/repository", "Contract repository | Fernway", "contract repository", 590, 3, 1700, 1450, [1200, 1800], 7, [5, 8], 5, [3, 6], 78, 74, [["search", 3, 3, 7]], [], 29, 142, 1.8, "Aug 2026"),
    P("/features/approvals", "Approval workflows | Fernway", "contract approval software", 480, 18, 1300, 390, [1400, 2100], 2, [5, 8], 1, [3, 5], 37, 70, [["approval workflow", 1, 3, 7], ["approver", 0, 2, 5], ["audit trail", 0, 1, 3]], [["/", "Approval workflows route a contract to the right person.", "Approval workflows"]], 26, 0, 2.6, "Feb 2025"),
    P("/features/e-signature", "E-signature | Fernway", "e-signature for contracts", 1100, 5, 2900, 1100, [1100, 1600], 6, [5, 8], 4, [3, 6], 71, 73, [["legally binding", 0, 1, 3]], [], 25, 130, 1.9, "Jun 2026"),
    P("/templates", "Contract templates | Fernway", "contract templates", 9900, null, 600, 350, [1500, 2600], 2, [8, 14], 0, [6, 12], 29, 69, [["free", 0, 3, 9], ["download", 0, 2, 6], ["nda template", 0, 1, 3], ["clause", 1, 3, 8]], [["/blog/nda-guide", "Start from a reviewed NDA in our contract templates.", "contract templates"]], 30, 0, 4.2, "Nov 2024"),
    P("/blog/contract-checklist", "Contract review checklist (2025)", "contract review checklist", 1600, 9, 5200, 1700, [1600, 2400], 9, [7, 11], 3, [3, 6], 66, 75, [["red flags", 0, 1, 4], ["termination clause", 1, 2, 5]], [], 32, 151, 2.2, "Apr 2025"),
    P("/blog/saas-contracts", "Managing SaaS contracts", "saas contract management", 880, 16, 2100, 900, [1500, 2200], 5, [6, 9], 1, [3, 5], 52, 71, [["vendor", 1, 3, 7], ["auto-renewal", 0, 2, 5], ["spend", 0, 1, 4]], [["/features/renewals", "Renewal reminders matter most for SaaS contract management.", "SaaS contract management"]], 23, 118, 2.4, "Feb 2025"),
    P("/blog/nda-guide", "What is an NDA?", "what is an nda", 6600, 34, 1900, 1200, [1400, 2200], 6, [6, 10], 1, [2, 5], 55, 78, [["mutual nda", 0, 1, 4], ["confidential information", 1, 3, 8]], [], 15, 120, 2.0, "Sep 2024"),
    P("/pricing", "Pricing | Fernway", "fernway pricing", 90, 1, 300, 420, [300, 800], 3, [2, 5], 0, [0, 2], 70, 60, [], [], 17, 110, 1.6, "Oct 2026"),
    P("/security", "Security | Fernway", "contract software security", 140, 27, 260, 300, [800, 1400], 2, [4, 7], 0, [1, 3], 34, 66, [["soc 2", 0, 1, 3], ["encryption", 0, 1, 4]], [], 17, 0, 1.9, "Dec 2024"),
  ];
}
/** One page checked against the top pages for one keyword. Uses the Content Audit's crawl when the page is known. */
export function demoPageCheck(url: string, keyword: string, known?: SitePage): Omit<PageCheck, "id" | "state" | "ranAt"> {
  const h = (() => { let x = 0; for (const c of url + keyword) x = (x * 31 + c.charCodeAt(0)) >>> 0; return x; })();
  const words = known?.words ?? 500 + (h % 1400);
  const wordRange: [number, number] = known?.wordRange ?? [1400, 2300];
  const base = [["contract repository", 2, 6], ["approval", 3, 8], ["e-signature", 2, 6], ["renewal date", 2, 6], ["templates", 2, 5], ["notice period", 1, 4]] as [string, number, number][];
  const terms = [...(known?.missingTerms.map((t) => [t.term, t.min, t.max] as [string, number, number]) ?? []), ...base].filter((t, i, a) => a.findIndex((x) => x[0] === t[0]) === i).slice(0, 8).map(([term, min, max], i) => {
    const used = known?.missingTerms.find((t) => t.term === term)?.used ?? ((h >> i) % 5);
    return { term, used, min, max, action: (used < min ? "add" : used > max ? "remove" : "keep") as "add" | "remove" | "keep" };
  });
  const body = (h % 4) + 1;
  return {
    url, keyword, score: known?.score ?? 35 + (h % 40), topAvg: known?.topAvg ?? 68 + (h % 8),
    words: { body: words, headings: known?.headings ?? 3 + (h % 5), paragraphs: Math.round(words / 70), bold: h % 6 }, wordRange,
    terms, exact: { title: known ? Number(known.title.toLowerCase().includes(keyword)) : url === "/" ? 0 : 1, h1: known ? Number(known.title.toLowerCase().includes(keyword)) : (h % 2), body, range: [3, 7] }, partial: { body: body + 4 + (h % 5), range: [8, 16] },
    structure: { h1: 1, h2: known?.headings ?? 3 + (h % 5), h2Range: known?.headingRange ?? [6, 9], images: known?.images ?? h % 4, imageRange: known?.imageRange ?? [3, 6], missingAlt: h % 3 },
    titleLength: known?.titleLength ?? 24 + (h % 40), metaLength: known?.metaLength ?? (h % 3 === 0 ? 0 : 110 + (h % 60)),
    linkIdeas: known?.linkIdeas ?? [], ttfb: 0.3 + (h % 6) / 10, load: known?.lcp ?? 1.6 + (h % 30) / 10,
    wrongPage: known && known.keyword !== keyword && known.position && known.position > 20 ? undefined : undefined,
  };
}

/** Home's numbers for the demo company: this period, the previous one, and a 12-point trend, scaled to the
 * period picked. Real workspaces read the same shape from their own tools (CRM, Analytics, Search Console, ad
 * accounts). */
export type HomeNumber = { now: number; prev: number; series: number[] };
const HOME_28: Record<string, { now: number; prev: number; shape: number[] }> = {
  pipeline: { now: 86400, prev: 71200, shape: [52, 58, 55, 61, 64, 60, 68, 72, 70, 76, 81, 86] },
  meetings: { now: 14, prev: 11, shape: [8, 9, 9, 10, 11, 10, 11, 12, 12, 13, 13, 14] },
  conversions: { now: 61, prev: 54, shape: [44, 47, 46, 50, 52, 51, 54, 55, 57, 58, 60, 61] },
  clicks: { now: 3840, prev: 3310, shape: [2900, 3000, 3050, 3100, 3200, 3250, 3310, 3420, 3500, 3610, 3700, 3840] },
  spend: { now: 4920, prev: 4410, shape: [3900, 4000, 4100, 4150, 4300, 4410, 4450, 4500, 4600, 4700, 4800, 4920] },
  cpa: { now: 112, prev: 94, shape: [90, 92, 91, 94, 93, 96, 99, 101, 104, 106, 109, 112] },
  reach: { now: 32920, prev: 27100, shape: [21000, 22400, 23000, 24800, 25500, 27100, 27900, 28600, 30100, 31000, 32000, 32920] },
  nlclicks: { now: 8.9, prev: 7.4, shape: [6.8, 7.1, 7.0, 7.4, 7.2, 7.6, 7.9, 8.1, 8.3, 8.6, 8.7, 8.9] },
  replies: { now: 12, prev: 9, shape: [7, 8, 8, 9, 9, 10, 10, 11, 11, 11, 12, 12] },
  // Every other number a connected tool gives.
  won: { now: 41200, prev: 36800, shape: [30, 31, 33, 32, 34, 35, 36, 37, 38, 39, 40, 41] },
  winrate: { now: 24, prev: 21, shape: [19, 20, 20, 21, 21, 22, 22, 23, 23, 23, 24, 24] },
  dealsize: { now: 13700, prev: 12900, shape: [12, 12, 12.5, 12.9, 13, 13, 13.2, 13.3, 13.4, 13.5, 13.6, 13.7] },
  newdeals: { now: 19, prev: 16, shape: [10, 11, 12, 12, 13, 14, 15, 16, 16, 17, 18, 19] },
  sessions: { now: 18400, prev: 16900, shape: [150, 152, 155, 158, 160, 162, 165, 169, 172, 176, 180, 184] },
  visitors: { now: 12100, prev: 11300, shape: [100, 102, 104, 105, 107, 109, 110, 113, 115, 117, 119, 121] },
  convrate: { now: 3.3, prev: 3.2, shape: [3.0, 3.1, 3.1, 3.2, 3.1, 3.2, 3.2, 3.3, 3.2, 3.3, 3.3, 3.3] },
  impressions: { now: 142000, prev: 128000, shape: [110, 114, 116, 120, 123, 128, 130, 133, 135, 138, 140, 142] },
  ctr: { now: 2.7, prev: 2.6, shape: [2.4, 2.5, 2.5, 2.6, 2.6, 2.6, 2.6, 2.7, 2.6, 2.7, 2.7, 2.7] },
  position: { now: 14, prev: 16, shape: [18, 17, 17, 16, 16, 16, 15, 15, 15, 14, 14, 14] },
  adclicks: { now: 2210, prev: 1980, shape: [170, 175, 180, 185, 190, 198, 200, 205, 210, 214, 218, 221] },
  roas: { now: 3.1, prev: 2.8, shape: [2.6, 2.6, 2.7, 2.7, 2.8, 2.8, 2.9, 2.9, 3.0, 3.0, 3.1, 3.1] },
  liengage: { now: 4.2, prev: 3.8, shape: [3.5, 3.6, 3.6, 3.8, 3.7, 3.9, 4.0, 4.0, 4.1, 4.1, 4.2, 4.2] },
  followers: { now: 6120, prev: 5840, shape: [560, 565, 570, 575, 579, 584, 590, 595, 600, 604, 608, 612] },
  subscribers: { now: 3480, prev: 3310, shape: [300, 305, 310, 315, 320, 331, 333, 336, 339, 342, 345, 348] },
  nlopen: { now: 46, prev: 44, shape: [42, 43, 43, 44, 44, 44, 45, 45, 45, 46, 46, 46] },
  sent: { now: 4820, prev: 4100, shape: [300, 320, 340, 360, 380, 410, 420, 440, 450, 460, 470, 482] },
  replyrate: { now: 3.4, prev: 3.0, shape: [2.8, 2.9, 2.9, 3.0, 3.0, 3.1, 3.1, 3.2, 3.3, 3.3, 3.4, 3.4] },
  bounce: { now: 1.8, prev: 2.4, shape: [2.6, 2.5, 2.4, 2.4, 2.3, 2.2, 2.1, 2.0, 2.0, 1.9, 1.9, 1.8] },
  visitorcos: { now: 214, prev: 188, shape: [150, 155, 160, 168, 175, 188, 190, 196, 200, 205, 210, 214] },
};
const RATES = new Set(["cpa", "nlclicks", "replies", "winrate", "dealsize", "convrate", "ctr", "position", "roas", "liengage", "nlopen", "replyrate", "bounce", "followers", "subscribers"]);
export function homeNumbers(range: 7 | 28 | 90): Record<string, HomeNumber> {
  const k = range / 28;
  return Object.fromEntries(Object.entries(HOME_28).map(([id, v]) => {
    const scale = (n: number) => (RATES.has(id) ? n : id === "meetings" || id === "conversions" ? Math.round(n * k) : Math.round(n * k));
    return [id, { now: scale(v.now), prev: scale(v.prev), series: v.shape.map(scale) }];
  }));
}
/** The quarter so far, for the goal bar (Q4 started 1 Oct). Targets are the customer's own; these are the demo's. */
export const HOME_QUARTER = { pipeline: { booked: 86400, target: 250000 }, meetings: { booked: 14, target: 45 }, budget: 5500, targetCpa: 100 };

// ---- Site structure: the approved mock's sample numbers ---------------------------------------------------
type SS = import("./structure").SiteStructure; type SF = import("./structure").SFolder; type SP = import("./structure").SPattern; type SO = import("./structure").SOutline; type SK = import("./structure").Kind;
const brandName = (d: string) => ({ "pandadoc.com": "PandaDoc", "contractworks.com": "ContractWorks", "spotdraft.com": "SpotDraft" } as Record<string, string>)[d] ?? d.split(".")[0]!.replace(/^./, (c) => c.toUpperCase());
/** One sample page per pattern, as the mock drew them (the brand swapped in). */
function structOutline(kind: SK, b: string, rival: string): SO | null {
  const B = (tag: string, text: string, note = "") => ({ tag, text, note });
  if (kind === "integrations") return { url: "/integrations/salesforce", words: 650, links: 14, schema: ["SoftwareApplication", "FAQPage", "BreadcrumbList"], linksTo: "The integrations hub, 6 related integrations, 2 blog posts", cta: "Connect Salesforce (above the fold and at the end)",
    blocks: [B("H1", `${b} + Salesforce`, "app logo pair"), B("P", "What it does", "~60 words"), B("H2", "How it works", "3 numbered steps"), B("H2", "What teams use it for", "3 cards"), B("H2", "Questions", "5 FAQs"), B("H2", "Related integrations", "6 links"), B("CTA", "Connect Salesforce", "button")] };
  if (kind === "templates") return { url: "/templates/nda/mutual-nda", words: 900, links: 11, schema: ["HowTo", "FAQPage", "BreadcrumbList"], linksTo: "Its type hub (/templates/nda/), 8 related templates", cta: "Use this template free (download above the fold)",
    blocks: [B("H1", "Mutual NDA template", "download button beside it"), B("IMG", "Preview of the document", "first page"), B("H2", "What to include", "8 clauses as H3s"), B("H2", "How to use it", "4 steps"), B("H2", "Questions", "6 FAQs"), B("H2", "Related templates", "8 links")] };
  if (kind === "comparisons") return { url: `/vs/${rival.toLowerCase()}`, words: 1800, links: 9, schema: ["Product", "FAQPage"], linksTo: "Pricing, 3 other comparisons, customer stories", cta: "Switch in a day (book a call)",
    blocks: [B("H1", `${b} vs ${rival}`), B("BOX", "The short answer", "verdict in 3 lines"), B("TBL", "Side-by-side", "14 rows"), B("H2", "Pricing", "two plans compared"), B("H2", "How to switch", "4 steps"), B("H2", "What customers say", "3 quotes"), B("CTA", "Switch in a day", "button")] };
  if (kind === "glossary") return { url: "/glossary/indemnity-clause", words: 350, links: 12, schema: ["DefinedTerm", "BreadcrumbList"], linksTo: "10 related terms, 1 template", cta: `Try ${b} free (end of page)`,
    blocks: [B("H1", "What is an indemnity clause?"), B("P", "Definition", "~40 words, answers first"), B("H2", "Example", "quoted clause"), B("H2", "Related terms", "10 links"), B("CTA", `Try ${b} free`, "button")] };
  if (kind === "lang") return { url: "/de/integrations/salesforce", words: 650, links: 14, schema: ["Same as English"], linksTo: "The same pages in German, French and Spanish", cta: "Same as English",
    blocks: [B("—", "Machine-translated copies of the English pages"), B("—", "Most get no search traffic", "33,410 pages, 1,100 visits")] };
  return null;
}
const PLAN_KW: Partial<Record<SK, string[]>> = {
  integrations: ["salesforce contract management integration", "hubspot contract management", "slack contract approvals"],
  comparisons: ["ironclad alternatives", "pandadoc alternatives", "juro vs ironclad"],
  templates: ["mutual nda template", "master services agreement template", "contractor agreement template"],
  glossary: ["what is an indemnity clause", "auto renewal clause", "limitation of liability clause"],
};
type Spec = [path: string, kind: SK, pages: number, traffic: number | null, kw: number, kids?: [string, number | null, number | null, number | null, ("page" | "more")?][], pattern?: [shape: string, since: string]];
function demoSite(domain: string, total: number, rows: Spec[], take?: [string, SK | undefined, boolean?][]): SS {
  const b = brandName(domain), rival = domain === "pandadoc.com" ? "Ironclad" : "PandaDoc";
  const folders: SF[] = rows.map(([path, kind, pages, traffic, kw, kids, pat]) => ({ path, kind, pages, traffic, kw, ...(pat ? { pattern: true } : {}),
    kids: (kids ?? []).map(([p, pg, t, k, x]) => ({ path: p, pages: pg, traffic: t, kw: k, ...(x === "page" ? { page: true } : x === "more" ? { more: true } : {}) })) }));
  const patterns: SP[] = rows.filter((r) => r[6]).map(([path, kind, pages, traffic, , , pat]) => ({ shape: pat![0], section: path, kind, pages, traffic, since: pat![1], sample: structOutline(kind, b, rival)?.url ?? null, outline: structOutline(kind, b, rival), keywords: PLAN_KW[kind] ?? [] }));
  const byKind: Partial<Record<SK, number>> = {}; const byPath: Record<string, number> = {};
  for (const f of folders) { byKind[f.kind] = (byKind[f.kind] ?? 0) + (f.pages ?? 0); byPath[f.path] = f.pages ?? 0; for (const k of f.kids) if (!k.page && !k.more) byPath[k.path] = k.pages ?? 0; }
  return { domain, mine: false, period: "2026-11", at: "2026-11-02T06:00:00Z", pages: folders.reduce((n, f) => n + (f.pages ?? 0), 0), traffic: total, folders, patterns, files: { read: 64, total: 64, capped: false },
    takeaways: take ? take.map(([text, kind, skip]) => ({ text, ...(kind ? { kind, keywords: skip ? [] : PLAN_KW[kind] ?? [] } : {}), ...(skip ? { skip } : {}) })) : null, takeawayStatus: take ? "done" : "none", byKind, byPath };
}
/** Site structure for Fernway and its competitors (the mock's sample site is the first competitor). */
export function demoStructures(site: string, competitors: string[]): { mine: SS; sites: SS[] } {
  const mine: SS = { ...demoSite(site, 6200, [
    ["/blog/", "blog", 86, 3600, 410, [["/blog/contract-management/", 31, 1700, 190], ["/blog/legal-ops/", 12, 600, 80], ["/blog/how-to/", 20, 900, 110]]],
    ["/customers/", "customers", 18, 560, 40],
    ["/features/", "product", 32, 900, 120, undefined, ["/features/{page}", "2024-01"]],
    ["/integrations/", "integrations", 12, 180, 22],
    ["Other", "other", 66, 960, 90],
  ]), mine: true, slugs: ["salesforce", "hubspot"] };
  mine.byPath["/pricing"] = 1;
  const big = (domain: string) => demoSite(domain, 149000, [
    ["/integrations/", "integrations", 3104, 61200, 18900, [["/integrations/salesforce", 1, 4100, 610, "page"], ["/integrations/hubspot", 1, 3200, 480, "page"], ["/integrations/slack", 1, 2450, 390, "page"], ["… 3,101 more pages", null, 51450, null, "more"]], ["/integrations/{app}", "2024-03"]],
    ["/blog/", "blog", 1238, 44700, 21300, [["/blog/contract-management/", 214, 18200, 7800], ["/blog/legal-ops/", 160, 9900, 4100], ["/blog/how-to/", 402, 8300, 5200]]],
    ["/templates/", "templates", 8214, 17900, 9400, [["/templates/nda/", 1120, 6200, 2900], ["/templates/msa/", 940, 4800, 2100]], ["/templates/{type}/{name}", "2023-06"]],
    ["/vs/", "comparisons", 45, 13400, 2100, undefined, ["/vs/{competitor}", "2025-01"]],
    ["/glossary/", "glossary", 1860, 6000, 4200, undefined, ["/glossary/{term}", "2024-09"]],
    ["/customers/", "customers", 212, 2900, 940],
    ["/pricing", "pricing", 1, 1500, 310],
    ["/de/ /fr/ /es/", "lang", 33410, 1100, 2600, undefined, ["/{lang}/…", "2025-02"]],
    ["Other", "other", 126, 200, 90],
  ], [
    ["41% of their search traffic comes from 3,104 integration pages built on one template. You have 12.", "integrations"],
    ["45 comparison pages bring 9%: verdict first, a 14-row table, then how to switch. You have none.", "comparisons"],
    ["8,214 template pages bring 12%. Each puts the download beside the title.", "templates"],
    ["33,410 translated pages bring under 1% of traffic.", "lang", true],
  ]);
  const mid = (domain: string) => demoSite(domain, 52000, [
    ["/blog/", "blog", 910, 26500, 9800, [["/blog/guides/", 320, 11200, 4100], ["/blog/sales/", 280, 8100, 3000]]],
    ["/integrations/", "integrations", 420, 11400, 3900, [["/integrations/salesforce", 1, 2100, 300, "page"], ["… 419 more pages", null, 9300, null, "more"]], ["/integrations/{app}", "2024-06"]],
    ["/vs/", "comparisons", 18, 5700, 900, undefined, ["/vs/{competitor}", "2025-04"]],
    ["/glossary/", "glossary", 310, 3100, 1500, undefined, ["/glossary/{term}", "2024-11"]],
    ["/customers/", "customers", 64, 1600, 300],
    ["Other", "other", 1218, 3700, 600],
  ], [
    ["22% of their search traffic comes from 420 integration pages. You have 12.", "integrations"],
    ["18 comparison pages bring 11%. You have none.", "comparisons"],
    ["310 glossary pages bring 6%: short definitions that link to each other.", "glossary"],
  ]);
  const small = (domain: string, total: number, blog: number) => demoSite(domain, total, [
    ["/blog/", "blog", blog, Math.round(total * 0.62), Math.round(blog * 4)],
    ["/customers/", "customers", 22, Math.round(total * 0.09), 60],
    ["/vs/", "comparisons", 6, Math.round(total * 0.08), 120],
    ["/pricing", "pricing", 1, Math.round(total * 0.05), 40],
    ["Other", "other", 341, Math.round(total * 0.16), 200],
  ], [
    [`${blog} blog posts bring 62% of their search traffic. You have 86.`, "blog"],
    ["6 comparison pages bring 8%. You have none.", "comparisons"],
  ]);
  const sites = competitors.map((d, i) => (i === 0 ? big(d) : i === 1 ? mid(d) : small(d, 18000 - i * 2500, 240 - i * 20)));
  return { mine, sites };
}
