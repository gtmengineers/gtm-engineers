// @demo-data — Search's demo records in the shapes lib/views/search.ts reads. The demo serves them as they are; the
// local seed (scripts/seed-search.ts) writes the same records into the warehouse for our demo company, so the live
// app starts with the same numbers. Built from the fixtures (components/agent-search/scenes/fixtures).
import { ANSWERS, AUDIT, BANDS, CHANGES, CLICKS_WEEKS, COMPETITORS, IRONCLAD_KEYWORDS, IRONCLAD_LINKS, IRONCLAD_PAGES, IRONCLAD_STRUCTURE, KW_RESEARCH, NAMED_WEEKS, QUERIES, QUESTION, RANK_PAGES, SERP, SITE } from "@/components/agent-search/scenes/fixtures";
import { spark, type SearchData } from "@/lib/views/search";

export function fixtureSearchData(): SearchData {
  return {
    site: SITE,
    competitors: COMPETITORS.map((c) => ({ ...c })),
    changes: CHANGES.map((c) => ({ ...c })),
    compKeywords: IRONCLAD_KEYWORDS.map((k) => ({ ...k })),
    compPages: IRONCLAD_PAGES.map((p) => ({ ...p })),
    compLinks: IRONCLAD_LINKS.map((l) => ({ ...l })),
    compStructure: IRONCLAD_STRUCTURE.map((s) => ({ ...s })),
    compAds: [
      { id: "ad1", where: "Google Ads", kw: "contract management software", text: "{name}: AI contract management for every team. Book a demo.", lp: "{domain}/demo" },
      { id: "ad2", where: "Google Ads", kw: "clm software", text: "The #1 CLM on G2. See why legal teams switch to {name}.", lp: "{domain}/clm" },
      { id: "ad3", where: "LinkedIn", kw: "Legal ops, 200–5,000 people", text: "Your contracts, finally searchable. Free renewal checklist.", lp: "{domain}/blog/renewal-checklist" },
    ],
    prompts: [
      { id: "q1", p: QUESTION, topic: "Choosing a tool", chatgpt: "Not named", gemini: "Named · 2 of 3", overview: "Not named", vol: "Changes often" },
      { id: "q2", p: "How do I track contract renewals?", topic: "Renewals", chatgpt: "Named · 1 of 3", gemini: "Named · 3 of 3", overview: "Cited", vol: "Steady" },
      { id: "q3", p: "What is a clause library?", topic: "Clauses", chatgpt: "Cited", gemini: "Not named", overview: "Not named", vol: "Steady" },
      { id: "q4", p: "Alternatives to Ironclad for startups", topic: "Choosing a tool", chatgpt: "Not named", gemini: "Named · 1 of 3", overview: "Not named", vol: "Changes often" },
      { id: "q5", p: "How to automate contract approvals", topic: "Approvals", chatgpt: "Named · 2 of 3", gemini: "Named · 2 of 3", overview: "Cited", vol: "Steady" },
      { id: "q6", p: "Best way to store signed contracts", topic: "Renewals", chatgpt: "Not named", gemini: "Not named", overview: "Not named", vol: "Some change" },
    ],
    promptSuggestions: ["Clause library software for small teams", "How to stop missing auto-renewals", "Is Fernway good for legal ops?", "Contract management for a 20-person legal team"],
    answers: ANSWERS.map((a) => ({ ...a })),
    fanout: [
      { id: "f1", engine: "ChatGPT", q: "best contract management software small legal team 2026", top: "g2.com/categories/contract-management" },
      { id: "f2", engine: "ChatGPT", q: "contract management software reviews small business", top: "capterra.com/contract-management-software" },
      { id: "f3", engine: "Gemini", q: "clm tools for small legal teams", top: `${SITE}/guides/contract-approval-workflow` },
      { id: "f4", engine: "AI Overview", q: "{prompt}", top: "ironclad.com" },
    ],
    namedWeeks: NAMED_WEEKS.map((w) => ({ ...w })),
    tracked: [
      ...IRONCLAD_KEYWORDS.map((k, i) => ({ kw: k.keyword, pos: k.you, change: [2, 0, 1, 0, -1, 0, 0, 0][i] ?? 0, best: k.you ? Math.max(1, k.you - 2) : undefined, sv: k.sv, page: k.you ? `/guides/${k.keyword.replace(/\s+/g, "-")}` : undefined, serp: ["AI Overview · People also ask", "AI Overview", "People also ask", "Video", "AI Overview", "Reviews", "Video · People also ask", "People also ask"][i]!, country: "United States", spark: spark(i + 2) })),
      { kw: "nda template", pos: 7.8, change: -1, best: 6, sv: 5400, page: "/guides/nda-template", serp: "AI Overview", country: "United States", spark: spark(11) },
      { kw: "saas contract", pos: 11.4, change: -4, best: 7, sv: 3200, page: "/guides/saas-contracts", serp: "People also ask", country: "United States", spark: spark(12) },
    ],
    kwResearch: KW_RESEARCH.map(({ inPlan: _i, ...r }) => r),
    clicksWeeks: CLICKS_WEEKS.map((w) => ({ ...w })),
    queries: QUERIES.map((q) => ({ ...q })),
    rankPages: RANK_PAGES.map((p) => ({ ...p })),
    bands: BANDS.map((b) => [...b] as [string, number, number]),
    goal: { goal: "1,200 clicks a month by March", now: "812 a month", nowSub: "68% of the way · on pace for April", path: "4 refreshes and 6 new pages in the plan" },
    bing: "Not connected. Adds Bing and Copilot clicks next to Google's.",
    audit: AUDIT.map((a) => ({ ...a, fixes: [...a.fixes] })),
    pagesOnSite: 52,
    plan: ([["Clause library: the complete guide", "clause library", "Your turn", "Dec 12"], ["Auto-renewal clauses explained", "auto renewal clause", "Writing", "Dec 15"], ["Contract management for startups", "contract management for startups", "Planned", "Dec 19"], ["Contract obligations tracking", "contract obligations", "Planned", "Jan 6"], ["Vendor contract template", "vendor contract template", "Idea", "Jan 13"], ["Legal ops metrics that matter", "legal ops metrics", "Idea", "Jan 20"]] as const)
      .map(([title, kw, stage, due], i) => ({ id: `r${i + 1}`, title, kw, stage, due })),
    serp: SERP.map((s) => ({ ...s })),
    cannibal: [
      { id: "c1", kw: "contract renewal checklist", a: "/guides/contract-renewal-checklist", b: "/blog/renewal-reminders", pos: "12 · 31" },
      { id: "c2", kw: "nda template", a: "/guides/nda-template", b: "/templates/nda", pos: "8 · 19" },
      { id: "c3", kw: "clause library", a: "/guides/clause-library", b: "/features/clauses", pos: "7 · 24" },
    ],
  };
}
