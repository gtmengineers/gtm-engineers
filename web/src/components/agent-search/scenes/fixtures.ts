// @demo-data — Made-up Fernway data for the Search screens Phase A adds (phase-a/search/flows.md §4 gap list). Fernway sells
// contract software to US legal and ops teams; its guides live at fernway.io/guides/. Phase B swaps each list for the
// real store / API; the shapes stay. Data tools are named; where we get them from never is.

export const SITE = "fernway.io";
export const GUIDES = "fernway.io/guides";

/* ---------------------------------------------------------------- data tools behind a run (Q6: footer + hover) */
export type ToolStep = { step: string; tool: string; outcome: "ok" | "failed" | "backup" | "skipped"; cost: string; note?: string };
export const TOP10_TOOLS: ToolStep[] = [
  { step: "Search results (top 10)", tool: "DataForSEO", outcome: "ok", cost: "$0.02" },
  { step: "Keyword numbers (SV, KD)", tool: "Ahrefs", outcome: "ok", cost: "$0.02" },
  { step: "Read the 10 pages", tool: "Crawl4AI", outcome: "ok", cost: "$0.01" },
  { step: "Intent and relevance", tool: "GTM Engineers check", outcome: "ok", cost: "$0.00" },
];
export const PLAN_TOOLS: ToolStep[] = [
  { step: "Read your site", tool: "Crawl4AI", outcome: "ok", cost: "$0.01" },
  { step: "Keywords you and 5 competitors rank for", tool: "Ahrefs", outcome: "failed", cost: "$0.00", note: "Out of capacity" },
  { step: "Same, from the backup", tool: "DataForSEO", outcome: "backup", cost: "$0.15" },
  { step: "Keyword numbers (SV, KD)", tool: "DataForSEO", outcome: "ok", cost: "$0.04" },
  { step: "Group into topics, buying stage", tool: "GTM Engineers check", outcome: "ok", cost: "$0.00" },
];

/* ---------------------------------------------------------------- competitor report (Ahrefs-style, Q15 A) */
export type Competitor = { domain: string; name: string; dr: number; traffic: number; keywords: number; pages: number; links: number; read: string; gaps: number; watch: boolean; failed?: boolean; ads: number; ai: number };
export const COMPETITORS: Competitor[] = [
  { domain: "ironclad.com", name: "Ironclad", dr: 78, traffic: 48200, keywords: 6120, pages: 412, links: 18400, read: "Dec 4", gaps: 5, watch: true, ads: 3, ai: 4 },
  { domain: "juro.com", name: "Juro", dr: 71, traffic: 31600, keywords: 4380, pages: 286, links: 9100, read: "Dec 4", gaps: 4, watch: true, ads: 2, ai: 3 },
  { domain: "spotdraft.com", name: "SpotDraft", dr: 64, traffic: 12900, keywords: 2210, pages: 174, links: 3900, read: "Dec 4", gaps: 3, watch: true, ads: 1, ai: 2 },
  { domain: "contractworks.com", name: "ContractWorks", dr: 58, traffic: 8400, keywords: 1560, pages: 98, links: 2700, read: "Dec 4", gaps: 2, watch: false, failed: true, ads: 0, ai: 1 },
];
export const YOU = { domain: SITE, name: "Fernway", dr: 41, traffic: 2350, keywords: 610, pages: 52, links: 820 };

export type CompKeyword = { id: string; keyword: string; sv: number; kd: number; them: number; you?: number; url: string; intent: string };
export const IRONCLAD_KEYWORDS: CompKeyword[] = [
  { id: "k1", keyword: "contract management software", sv: 9900, kd: 72, them: 2, you: 38, url: "/contract-management-software", intent: "Choosing a tool" },
  { id: "k2", keyword: "contract lifecycle management", sv: 6600, kd: 68, them: 1, url: "/clm", intent: "Learning" },
  { id: "k3", keyword: "contract renewal checklist", sv: 880, kd: 22, them: 4, you: 12, url: "/blog/renewal-checklist", intent: "Learning" },
  { id: "k4", keyword: "clause library", sv: 720, kd: 31, them: 3, url: "/features/clause-library", intent: "Learning" },
  { id: "k5", keyword: "contract approval workflow", sv: 590, kd: 27, them: 5, you: 9, url: "/blog/approval-workflows", intent: "Learning" },
  { id: "k6", keyword: "auto renewal clause", sv: 1900, kd: 18, them: 6, url: "/blog/auto-renewal-clauses", intent: "Learning" },
  { id: "k7", keyword: "redlining software", sv: 1300, kd: 44, them: 3, url: "/features/redlining", intent: "Choosing a tool" },
  { id: "k8", keyword: "contract obligations tracking", sv: 480, kd: 19, them: 7, url: "/blog/obligation-tracking", intent: "Learning" },
];
export const IRONCLAD_PAGES: { id: string; url: string; title: string; traffic: number; keywords: number; top: string }[] = [
  { id: "p1", url: "/contract-management-software", title: "Contract management software", traffic: 9800, keywords: 412, top: "contract management software" },
  { id: "p2", url: "/clm", title: "What is contract lifecycle management?", traffic: 7200, keywords: 388, top: "contract lifecycle management" },
  { id: "p3", url: "/blog/auto-renewal-clauses", title: "Auto-renewal clauses: what to check", traffic: 2100, keywords: 96, top: "auto renewal clause" },
  { id: "p4", url: "/features/redlining", title: "Redlining in your browser", traffic: 1500, keywords: 64, top: "redlining software" },
  { id: "p5", url: "/blog/renewal-checklist", title: "The contract renewal checklist", traffic: 980, keywords: 41, top: "contract renewal checklist" },
];
export const IRONCLAD_LINKS: { id: string; from: string; dr: number; anchor: string; to: string; first: string }[] = [
  { id: "l1", from: "legaltechnews.com", dr: 82, anchor: "Ironclad's 2026 report", to: "/reports/state-of-contracts", first: "Nov 28" },
  { id: "l2", from: "g2.com", dr: 91, anchor: "Ironclad", to: "/", first: "Nov 21" },
  { id: "l3", from: "artificiallawyer.com", dr: 67, anchor: "clause library", to: "/features/clause-library", first: "Nov 19" },
  { id: "l4", from: "procurementmag.com", dr: 58, anchor: "contract renewal checklist", to: "/blog/renewal-checklist", first: "Nov 12" },
];
export const IRONCLAD_STRUCTURE: { folder: string; pages: number; traffic: number }[] = [
  { folder: "/blog/", pages: 214, traffic: 18600 }, { folder: "/features/", pages: 38, traffic: 9400 }, { folder: "/templates/", pages: 61, traffic: 7700 },
  { folder: "/customers/", pages: 52, traffic: 2100 }, { folder: "/reports/", pages: 9, traffic: 1900 },
];
export type Change = { id: string; site: string; kind: "new" | "changed" | "removed"; url: string; title: string; when: string; what: string; before?: string[]; after?: string[] };
export const CHANGES: Change[] = [
  { id: "c1", site: "ironclad.com", kind: "new", url: "/blog/obligation-tracking", title: "Contract obligations tracking: a guide", when: "Dec 3", what: "New guide · 2,400 words · targets contract obligations tracking (480 SV)" },
  { id: "c2", site: "ironclad.com", kind: "changed", url: "/blog/renewal-checklist", title: "The contract renewal checklist", when: "Dec 2", what: "Added a section and a template download", before: ["8 steps", "No template", "Updated 2024"], after: ["11 steps, adds notice periods and price uplift", "Free renewal template (sign-up)", "Updated Dec 2, 2026"] },
  { id: "c3", site: "juro.com", kind: "changed", url: "/pricing", title: "Pricing", when: "Dec 1", what: "Starter plan now $99 a month (was $149)", before: ["Starter $149/mo"], after: ["Starter $99/mo"] },
  { id: "c4", site: "spotdraft.com", kind: "removed", url: "/blog/clm-buyers-guide", title: "CLM buyer's guide", when: "Nov 30", what: "Page removed · it ranked #6 for clm buyers guide (210 SV)" },
];

/* ---------------------------------------------------------------- content audit (Q2 B: Large view) */
export type AuditRow = { id: string; url: string; title: string; score: number; target: number; clicks: number; change: number; pos: number; kw: string; group: "optimize" | "page2" | "fine"; fixes: string[] };
export const AUDIT: AuditRow[] = [
  { id: "a1", url: "/guides/saas-contracts", title: "SaaS contracts: a buyer's guide", score: 54, target: 78, clicks: 212, change: -38, pos: 11.4, kw: "saas contract", group: "optimize", fixes: ["Add a section on auto-renewal (5 of the top 10 have one)", "Answer: what is a SaaS agreement?", "Title is 71 characters; Google cuts it at 60"] },
  { id: "a2", url: "/guides/nda-template", title: "Free NDA template", score: 61, target: 74, clicks: 488, change: -21, pos: 7.8, kw: "nda template", group: "optimize", fixes: ["Add a mutual vs one-way comparison", "Two links point to a page that moved"] },
  { id: "a3", url: "/guides/contract-repository", title: "What is a contract repository?", score: 69, target: 76, clicks: 141, change: -12, pos: 13.1, kw: "contract repository", group: "page2", fixes: ["Add the terms: access controls, audit trail, search"] },
  { id: "a4", url: "/guides/redlining", title: "How to redline a contract", score: 66, target: 80, clicks: 96, change: -9, pos: 14.6, kw: "how to redline a contract", group: "page2", fixes: ["Add step pictures; 7 of the top 10 have them"] },
  { id: "a5", url: "/guides/contract-approval-workflow", title: "Contract approval workflow", score: 82, target: 78, clicks: 344, change: 18, pos: 4.2, kw: "contract approval workflow", group: "fine", fixes: [] },
  { id: "a6", url: "/guides/clause-library", title: "Clause library guide", score: 79, target: 77, clicks: 123, change: 6, pos: 6.9, kw: "clause library", group: "fine", fixes: [] },
];

/* ---------------------------------------------------------------- one-off tools (Q2 B: tool runs) */
export const KW_RESEARCH: { id: string; keyword: string; sv: number; kd: number; cpc: string; intent: string; inPlan?: boolean }[] = [
  { id: "r1", keyword: "contract renewal process", sv: 1300, kd: 24, cpc: "$6.10", intent: "Learning" },
  { id: "r2", keyword: "contract renewal letter", sv: 1000, kd: 12, cpc: "$3.40", intent: "Learning" },
  { id: "r3", keyword: "contract renewal reminder software", sv: 260, kd: 21, cpc: "$18.20", intent: "Choosing a tool" },
  { id: "r4", keyword: "auto renewal clause example", sv: 590, kd: 15, cpc: "$4.80", intent: "Learning", inPlan: true },
  { id: "r5", keyword: "contract expiration tracking", sv: 390, kd: 19, cpc: "$14.70", intent: "Choosing a tool" },
  { id: "r6", keyword: "notice period for contract renewal", sv: 320, kd: 9, cpc: "$2.10", intent: "Learning" },
  { id: "r7", keyword: "evergreen contract", sv: 2400, kd: 28, cpc: "$5.30", intent: "Learning" },
];
export const SERP: { id: string; pos: number; domain: string; title: string; words: number; dr: number; score: number; type: string }[] = [
  { id: "s1", pos: 1, domain: "ironclad.com", title: "The contract renewal checklist (2026)", words: 2400, dr: 78, score: 84, type: "Guide" },
  { id: "s2", pos: 2, domain: "juro.com", title: "Contract renewals: a step-by-step checklist", words: 1900, dr: 71, score: 81, type: "Guide" },
  { id: "s3", pos: 3, domain: "pandadoc.com", title: "Contract renewal template", words: 1100, dr: 86, score: 72, type: "Template" },
  { id: "s4", pos: 4, domain: "contractworks.com", title: "10 steps to renew a contract", words: 1600, dr: 58, score: 76, type: "Listicle" },
  { id: "s5", pos: 5, domain: "reddit.com", title: "How do you track contract renewals?", words: 900, dr: 91, score: 48, type: "Forum" },
  { id: "s6", pos: 6, domain: "spotdraft.com", title: "Contract renewal: what in-house teams check", words: 2100, dr: 64, score: 79, type: "Guide" },
];

/* ---------------------------------------------------------------- rankings (Large: Queries · Pages · Keyword bands · Bing · Goal) */
export const QUERIES: { id: string; q: string; clicks: number; imp: number; ctr: string; pos: number; d: number }[] = [
  { id: "q1", q: "contract approval workflow", clicks: 84, imp: 2100, ctr: "4.0%", pos: 4.2, d: 2 },
  { id: "q2", q: "nda template", clicks: 61, imp: 5400, ctr: "1.1%", pos: 7.8, d: -1 },
  { id: "q3", q: "contract repository", clicks: 22, imp: 1900, ctr: "1.2%", pos: 3.0, d: -1 },
  { id: "q4", q: "clause library", clicks: 19, imp: 880, ctr: "2.2%", pos: 6.9, d: 3 },
  { id: "q5", q: "saas contract", clicks: 14, imp: 3200, ctr: "0.4%", pos: 11.4, d: -4 },
  { id: "q6", q: "contract renewal checklist", clicks: 9, imp: 760, ctr: "1.2%", pos: 12.0, d: 1 },
];
export const RANK_PAGES: { id: string; url: string; clicks: number; imp: number; pos: number; d: number }[] = [
  { id: "g1", url: "/guides/contract-approval-workflow", clicks: 92, imp: 2600, pos: 4.6, d: 2 },
  { id: "g2", url: "/guides/nda-template", clicks: 71, imp: 6100, pos: 8.1, d: -1 },
  { id: "g3", url: "/guides/saas-contracts", clicks: 31, imp: 4100, pos: 11.9, d: -3 },
  { id: "g4", url: "/guides/clause-library", clicks: 24, imp: 1100, pos: 7.2, d: 2 },
];
/** Clicks a week from Search Console, oldest first (the last 4 add up to the 812 a month in Goal). */
export const CLICKS_WEEKS: { label: string; clicks: number }[] = [["Oct 12", 168], ["Oct 19", 175], ["Oct 26", 181], ["Nov 2", 190], ["Nov 9", 196], ["Nov 16", 203], ["Nov 23", 201], ["Nov 30", 212]].map(([label, clicks]) => ({ label: label as string, clicks: clicks as number }));
/** Answers that name you each week, across ChatGPT, Gemini and AI Overview (6 questions × 3 engines). */
export const NAMED_WEEKS: { label: string; chatgpt: number; gemini: number; overview: number }[] = [["Oct 12", 1, 2, 1], ["Oct 19", 1, 3, 1], ["Oct 26", 2, 2, 1], ["Nov 2", 2, 3, 1], ["Nov 9", 2, 3, 2], ["Nov 16", 3, 3, 2], ["Nov 23", 2, 4, 2], ["Nov 30", 3, 4, 2]].map(([label, a, b, c]) => ({ label: label as string, chatgpt: a as number, gemini: b as number, overview: c as number }));
export const BANDS: [string, number, number][] = [["Top 3", 4, 1], ["4–10", 11, 2], ["11–20", 19, -1], ["21–50", 14, 0]];

/* ---------------------------------------------------------------- AI answers per question */
export type EngineAnswer = { engine: "ChatGPT" | "Gemini" | "AI Overview"; named: boolean; runs: string; brands: string[]; cites: string[]; quote: string };
export const QUESTION = "What's the best contract management software for a small legal team?";
export const ANSWERS: EngineAnswer[] = [
  { engine: "ChatGPT", named: false, runs: "0 of 3 runs", brands: ["Ironclad", "Juro", "SpotDraft"], cites: ["g2.com", "juro.com", "reddit.com"], quote: "For small legal teams, Juro and SpotDraft are popular for their simple setup; Ironclad suits larger teams…" },
  { engine: "Gemini", named: true, runs: "2 of 3 runs", brands: ["Juro", "Fernway", "Ironclad"], cites: ["fernway.io/guides/contract-approval-workflow", "capterra.com"], quote: "Fernway focuses on small legal and ops teams, with approval workflows and a clause library…" },
  { engine: "AI Overview", named: false, runs: "0 of 3 runs", brands: ["Ironclad", "PandaDoc"], cites: ["ironclad.com", "pandadoc.com"], quote: "Top options include Ironclad, PandaDoc and…" },
];

/* ---------------------------------------------------------------- AI site check */
export const BOTS: { bot: string; who: string; ok: boolean; note: string }[] = [
  { bot: "GPTBot", who: "ChatGPT", ok: true, note: "Allowed" },
  { bot: "OAI-SearchBot", who: "ChatGPT search", ok: true, note: "Allowed" },
  { bot: "Google-Extended", who: "Gemini", ok: false, note: "Blocked in robots.txt (line 14)" },
  { bot: "PerplexityBot", who: "Perplexity", ok: true, note: "Allowed" },
  { bot: "ClaudeBot", who: "Claude", ok: true, note: "Allowed" },
];

/* ---------------------------------------------------------------- publishing + setup */
export const REPOS: { name: string; desc: string; updated: string; risky?: boolean }[] = [
  { name: "fernway/website", desc: "Next.js marketing site · content/guides", updated: "2 hours ago" },
  { name: "fernway/docs", desc: "Help center (Docusaurus)", updated: "Yesterday" },
  { name: "fernway/app", desc: "The Fernway product code", updated: "Today", risky: true },
  { name: "fernway/brand", desc: "Logos and fonts", updated: "Oct 2" },
];
export const COLLECTIONS: { name: string; items: number; fields: string; ok: boolean; missing?: string }[] = [
  { name: "Guides", items: 38, fields: "Name, Slug, Body, Summary, SEO title, SEO description, Main image", ok: true },
  { name: "Blog posts", items: 112, fields: "Name, Slug, Post body, Author (required), Category (required)", ok: false, missing: "Author, Category" },
  { name: "Customer stories", items: 14, fields: "Name, Slug, Story, Logo", ok: true },
];

/* ---------------------------------------------------------------- plan */
export const UPLOAD_ROWS: { id: string; raw: string; keyword: string; type: string; date: string; to?: string; on: boolean }[] = [
  { id: "u1", raw: "Q1 BLOG: Contract renewal checklist (pillar!!)", keyword: "contract renewal checklist", type: "Guide", date: "Jan 6", on: true },
  { id: "u2", raw: "How to write an auto-renewal clause - draft v2", keyword: "auto renewal clause", type: "How-to", date: "Jan 13", on: true },
  { id: "u3", raw: "Ironclad vs Fernway (comparison)", keyword: "ironclad alternative", type: "Comparison", date: "Jan 20", on: true },
  { id: "u4", raw: "Clause library 101", keyword: "clause library", type: "Guide", date: "Jan 27", on: false },
  { id: "u5", raw: "LinkedIn carousel: 5 renewal mistakes", keyword: "", type: "LinkedIn post", date: "Jan 8", to: "LinkedIn", on: true },
  { id: "u6", raw: "Jan newsletter: renewals season", keyword: "", type: "Newsletter", date: "Jan 14", to: "Newsletter", on: true },
];
export const REMOVED: { id: string; title: string; kw: string; when: string; left: string }[] = [
  { id: "x1", title: "Contract management for startups", kw: "contract management for startups", when: "Nov 28", left: "83 days left" },
  { id: "x2", title: "Best CLM tools 2026", kw: "best clm software", when: "Nov 14", left: "69 days left" },
  { id: "x3", title: "What is an MSA?", kw: "what is an msa", when: "Oct 30", left: "54 days left" },
];
const HUGE_STAGES = ["Planned", "Brief", "Needs your OK", "Your AI is writing", "In review", "Approved", "Published"] as const;
const HUGE_TOPICS = ["contract renewal", "clause library", "nda", "saas contract", "approval workflow", "redlining", "obligations", "msa", "e-signature", "procurement"];
const HUGE_KINDS = ["checklist", "template", "guide", "examples", "best practices", "software", "process", "mistakes", "vs", "for small teams"];
export const HUGE_PLAN = Array.from({ length: 203 }, (_, i) => {
  const kw = `${HUGE_TOPICS[i % 10]} ${HUGE_KINDS[Math.floor(i / 10) % 10]}`;
  const d = new Date(Date.UTC(2026, 11, 7 + Math.floor(i / 2)));
  return { id: `h${i}`, kw, stage: HUGE_STAGES[i % 7]!, sv: 90 + ((i * 137) % 2400), kd: 8 + ((i * 29) % 50), date: d.toLocaleDateString("en-US", { month: "short", day: "numeric", timeZone: "UTC" }) };
});

/* ---------------------------------------------------------------- the article in the editor (Ghost, plain Inter) */
export const ARTICLE = {
  title: "The contract renewal checklist: 11 steps before the date",
  kw: "contract renewal checklist", sv: 880, kd: 22,
  url: `${GUIDES}/contract-renewal-checklist`,
  score: 74, target: 78, words: 1840,
  intro: "Most contracts renew without anyone deciding they should. A renewal checklist turns the date into a decision: keep, renegotiate or leave, with enough notice to act on it.",
  sections: [
    { h: "1. Find every contract that renews in the next 90 days", p: "Start from your contract repository, not from memory. Filter by renewal date and notice period, and sort by the date you must act, not the date it renews." },
    { h: "2. Check the notice period", p: "Many agreements need 30 to 90 days' written notice to cancel. Miss it and you are bound for another term. [NEED: share of Fernway customers who missed a notice date last year]" },
    { h: "3. Read the auto-renewal clause", p: "Look for evergreen terms, price uplifts on renewal and whether the new term matches the old one. Ironclad's 2026 report found most renewals carry an uplift." },
    { h: "4. Ask the people who use it", p: "A two-question survey to the team that uses the tool tells you more than the invoice does: do you still need it, and what would you change?" },
  ],
};
export const CHECKS: { id: string; text: string; fix: string; must: boolean }[] = [
  { id: "ch1", text: "A blank to fill: “[NEED: share of Fernway customers…]”", fix: "Fill it in", must: true },
  { id: "ch2", text: "Names a competitor (Ironclad) · needs your yes", fix: "Yes, OK to name Ironclad", must: true },
  { id: "ch3", text: "Add 3 terms: notice period, evergreen, price uplift", fix: "Ask your AI to add them", must: false },
  { id: "ch4", text: "No link to your Clause library guide", fix: "Add the link", must: false },
];
export const TERMS: [string, string, boolean][] = [["notice period", "4 of 3–6", true], ["auto-renewal", "6 of 4–8", true], ["evergreen", "0 of 1–3", false], ["price uplift", "0 of 1–2", false], ["contract repository", "2 of 1–3", true]];
