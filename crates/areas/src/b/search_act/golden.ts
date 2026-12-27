// Golden cases for the Rust port of Search's engine (crates/areas/src/b/search_act): the app's own lib/store run on a
// fixed workspace with a fixed clock and seed, each step's answer, the state after it and the jobs it asked for.
// Run from the app's folder (read only; nothing is written there):
//   cd .pa-ref && TZ=America/New_York APP_MODE=live NEXT_PUBLIC_APP_MODE=live node_modules/.bin/tsx --tsconfig tsconfig.json \
//     ../crates/areas/src/b/search_act/golden.ts > ../crates/areas/src/b/search_act/golden.json
const T = Date.UTC(2026, 11, 21, 15, 0, 0);
let cur = T;
const RealDate = Date;
class FakeDate extends RealDate {
  constructor(...a: unknown[]) { if (a.length === 0) super(cur); else super(...(a as [number])); }
  static now() { return cur; }
}
(globalThis as { Date: DateConstructor }).Date = FakeDate as unknown as DateConstructor;

type Step = [string, unknown[]];
type Case = { name: string; base?: string; patch?: Record<string, unknown>; steps?: Step[]; tick?: unknown[][]; ai?: boolean };

async function main() {
  const { act } = await import("@/lib/store/act");
  const { engineTick } = await import("@/lib/store/engine");
  const { initial, store } = await import("@/lib/store/state");
  const { withSeed } = await import("@/lib/uid");
  const { serverSettle, takeServerStarts } = await import("@/lib/store/live-jobs");
  const { aiStatus } = await import("@/lib/ai-connections");
  // The tick reads the AI status the tab last fetched; on the app's server it's never fetched (no writer). A case with
  // ai: true fakes one fetch that says Claude writes, to cover the engine's writing path.
  const setWriter = async (writer: string | null) => {
    const real = globalThis.fetch;
    globalThis.fetch = (async () => new Response(JSON.stringify({ writer }), { status: 200 })) as typeof fetch;
    try { await aiStatus(); } finally { globalThis.fetch = real; }
  };

  const page = (id: string, o: Record<string, unknown>) => ({
    id, keyword: `${id} keyword`, related: [], volume: 100, tp: 220, kd: 20, bp: 2, contentType: "Explainer", level: 3, action: "new", aiOverview: false,
    why: "From the plan.", section: "new", ticked: true, mine: false, ranks: { you: null }, gap: "missing",
    state: "queued", order: 0, due: "2026-12-24", versions: [], flags: [], notes: [], round: 0, proofIds: [], askProof: "no",
    log: [{ at: "Dec 1, 9:00 AM", text: "Approved at keyword review" }], ...o,
  });
  const research = (o: Record<string, unknown> = {}) => ({
    serp: [{ url: "https://a.com/x", words: 1200, readable: true }, { url: "https://b.com/y", words: 1800, readable: true }, { url: "https://c.com/z", words: 900, readable: false }],
    headings: [{ h: "What is it" }, { h: "How it works" }], wordRange: [1100, 1900], ...o,
  });
  const outline = (o: Record<string, unknown> = {}) => ({
    angle: "Plain", angles: [], titles: ["The title", "Another"], title: "The title", meta: "Meta line",
    sections: [{ h: "What is it", tag: "everyone", question: "What is it?", terms: [], block: "paragraph" }, { h: "FAQ", tag: "everyone", question: "FAQ", terms: [], block: "faq" }],
    linksOut: [{ url: "/blog/old-post", anchor: "old post" }], linksIn: [{ url: "/blog/hub", anchor: "hub" }], schema: "Article", target: 1500, ...o,
  });
  const words = (n: number) => Array.from({ length: n }, (_, i) => `word${i}`).join(" ");
  const blocks = [
    { id: "b1", kind: "h1", text: "The title" },
    { id: "b2", kind: "h2", text: "What customers saw" },
    { id: "b3", kind: "p", text: "[Add a customer result here: a real number or story from one of your customers.]" },
    { id: "b4", kind: "h2", text: "How it works" },
    { id: "b5", kind: "p", text: `It sends 45 reminders. ${words(60)}.` },
    { id: "b6", kind: "h2", text: "FAQ" },
    { id: "b7", kind: "faq", text: "Q: Why?\nA: Because." },
  ];
  const clean = blocks.map((b) => (b.id === "b3" ? { ...b, text: `Acme saw it work. ${words(10)}` } : b));
  const base = {
    ...initial(),
    setup: "done",
    context: { site: "fernway.io", company: "Fernway", pitch: "Contract software for small teams", offerings: ["Contract management", "Renewals"], buyers: "Ops leads",
      country: "United States", language: "English", sellerType: "product", voice: "Plain", productFacts: ["Reminders 90/60/30 days before renewal", "NOT for enterprise legal"], markets: ["Canada"] },
    connections: { searchConsole: true, claude: true, publish: { kind: "github", repo: "fernway/site", folder: "content/blog", branch: "main", merger: "Ana" } },
    competitors: [{ domain: "ironclad.com", why: "Same buyers", on: true }, { domain: "juro.com", why: "Same search", on: false }, { domain: "failco.com", why: "Test", on: true, reading: { at: T - 8000 } }, { domain: "slowco.com", why: "Test", on: true, reading: { at: T - 20000 } }],
    prompts: [{ id: "pr1", text: "best contract software" }],
    candidates: [
      { id: "c1", keyword: "contract renewal reminders", related: ["renewal reminder"], volume: 880, tp: 1900, kd: 22, bp: 3, section: "new", ticked: true, topic: "t-renewals", ranks: { you: null }, action: "new", why: "Good fit", mine: false, gap: "missing" },
      { id: "c2", keyword: "redline contracts", related: [], volume: 300, tp: 500, kd: 40, bp: 1, section: "notfor", ticked: false, notForReason: "You marked it not relevant", ranks: {}, action: "new", why: "x" },
      { id: "c3", keyword: "renewal tracking", related: [], volume: 200, tp: 300, kd: 10, bp: 2, section: "later", ticked: false, ranks: {}, action: "improve", url: "/features/renewals", why: "Improve /features/renewals: already on your site. Better coverage." },
      { id: "c4", keyword: "contract templates", related: ["contract template"], volume: 1200, tp: 2000, kd: 35, bp: 2, section: "new", ticked: true, topic: "t-templates", ranks: { you: 14 }, action: "new", why: "y" },
    ],
    topics: [{ id: "t-renewals", name: "Renewals", on: true }, { id: "t-templates", name: "Templates", on: true }],
    rules: ["Not for us: redlining"],
    proof: [{ id: "pf1", sourceId: "ps1", fact: "Acme cut missed renewals to 0 in 3 months.", type: "case study", date: "2026-10", topics: ["renewals"] }],
    proofSources: [{ id: "ps1", kind: "text", label: "Acme", status: "read" }, { id: "ps2", kind: "file", label: "deck.pdf", status: "reading" }],
    audit: { state: "done", ranAt: "Dec 1, 9:00 AM", pages: [
      { url: "/blog/contract-checklist", keyword: "contract checklist", score: 41, topAvg: 70, position: 12, volume: 500, words: 600, title: "Contract checklist" },
      { url: "/pricing", keyword: "contract software pricing", score: 30, topAvg: 66, volume: 300, words: 200, title: "Pricing" },
      { url: "/blog/unscored", keyword: "x", score: 0, topAvg: 0, unscored: true, title: "x" },
    ] },
    pages: [
      page("pq1", { order: 0, due: "2026-12-24" }),
      page("pq2", { order: 1, due: "2026-12-31", go: true, startError: "Out of money" }),
      page("pq3", { order: 2, due: "2026-12-20", startOn: "2026-12-20" }),
      page("pr", { state: "researching", order: -1, t: T - 9000, searchAs: undefined, basisTop: 5 }),
      page("po", { state: "researching", order: -2, research: research(), outline: outline(), t: T - 9000, linksTo: "/features/renewals" }),
      page("pm", { state: "researching", order: -3, research: research({ meaning: { term: "GTM", top: "go-to-market", options: [{ label: "go-to-market" }, { label: "Google Tag Manager" }] } }), t: T - 9000 }),
      page("pw", { state: "writing", order: -4, research: research(), outline: outline(), briefOk: true, t: T - 9000, proofIds: ["pf1"], instructions: "Keep it short", meaning: { term: "GTM", label: "go-to-market", not: ["Google Tag Manager"] } }),
      page("prv", { state: "review", order: -5, research: research(), outline: outline(), briefOk: true, round: 1, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks, by: "claude" }],
        flags: [
          { id: "f1", level: "red", blockId: "b5", kind: "No source", text: "45 has no source", fix: "It sends reminders.", state: "open" },
          { id: "f2", level: "amber", blockId: "b5", kind: "Long", text: "long", fix: "", state: "open" },
          { id: "f3", level: "red", blockId: "b3", kind: "Customer result needed", text: "add", fix: "", state: "open" },
        ],
        notes: [{ id: "n1", n: 1, round: 1, blockId: "b5", quote: "It sends", text: "shorter", status: "draft" }, { id: "n2", n: 2, round: 1, text: "what about price?", status: "needs", reply: "Tell me" }],
        ask: { what: "draft", email: "ana@fernway.io", sentAt: "2026-12-20T10:00:00.000Z", by: "you" } }),
      page("pclean", { state: "review", order: -6, research: research(), outline: outline(), round: 1, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks: clean, by: "claude" }], flags: [] }),
      page("pimp", { state: "review", order: -7, action: "improve", url: "/blog/contract-checklist", round: 1, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks: clean, by: "claude" }], flags: [], outline: outline() }),
      page("pch", { state: "changes", order: -8, research: research(), outline: outline(), round: 2, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks: clean, by: "claude" }], notes: [{ id: "n3", n: 1, round: 1, text: "simpler", status: "sent" }] }),
      page("pap", { state: "approved", order: -9, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks: clean, by: "claude" }], outline: outline(), publish: { kind: "github", merged: T - 400000, checkError: "Not live yet", liveGuess: "https://fernway.io/blog/pap", afterMergeChecks: 1, afterMergeAt: T - 400000 } }),
      page("ppr", { state: "pr", order: -10, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks: clean, by: "claude" }], outline: outline(), publish: { kind: "github", prUrl: "https://github.com/fernway/site/pull/42", prNumber: 42, liveGuess: "https://fernway.io/blog/ppr", prOpenedAt: T - 100000 } }),
      page("ppub", { state: "published", order: -11, versions: [{ v: 1, at: "Dec 2, 9:00 AM", blocks: clean, by: "claude" }], outline: outline(), publish: { kind: "github", liveUrl: "https://fernway.io/blog/ppub" }, results: { weeks: [], ai: [] } }),
      page("pold", { state: "queued", order: 3, action: "improve", url: "/pricing", due: "2027-01-07" }),
      page("pwait", { state: "waiting_claude", order: -12, research: research(), outline: outline(), briefOk: true }),
      page("pprop", { state: "proposed", order: 4, auto: true }),
    ],
    jobs: { "research:pr": { id: "sj_r", kind: "research", ref: "pr", at: T - 5000 }, "draft:pw": { id: "sj_d", kind: "draft", ref: "pw", at: T - 700000 }, "revise:pch": { id: "sj_v", kind: "revise", ref: "pch", at: T - 5000 }, "plan:plan": { id: "", kind: "plan", ref: "plan", at: T - 70000 } },
    pending: [{ kind: "toolRun", due: T - 1, data: { id: "tr1" } }, { kind: "keywordNotes", due: T - 1, data: {} }, { kind: "audit", due: T + 5000, data: {} }],
    toolRuns: [{ id: "tr1", kind: "serp", ref: "contract software", state: "running", startedAt: "2026-12-21T14:59:00.000Z" }],
    members: [{ email: "you", role: "Owner", state: "active" }, { email: "ana@fernway.io", role: "Member", state: "active", access: { search: "edit" } }, { email: "bo@fernway.io", role: "Admin", state: "invited" }],
    notifs: [{ id: "nt1", at: "Dec 2, 9:00 AM", text: "Draft ready", href: "/content/prv", read: false }],
    stops: [{ id: "st1", at: T - 1000, kind: "draft", ref: "pw", text: "Out of money", next: "money" }, { id: "st2", at: T - 900, kind: "audit", ref: "audit", text: "Connect Search Console", next: "gsc" }],
    keywordNotes: [{ id: "kn1", n: 1, round: 1, blockId: "c1", text: "we don't sell this", status: "sent" }, { id: "kn2", n: 2, round: 1, text: "what about templates?", status: "sent" },
      { id: "kn3", n: 3, round: 1, text: "we don't do contract templates", status: "sent" }, { id: "kn4", n: 4, round: 1, text: "more like this", status: "sent" }, { id: "kn5", n: 5, round: 1, text: "draft one", status: "draft" }],
    outreach: [{ domain: "list.com", brand: "Ironclad", state: "draft", at: "2026-12-01", subject: "Hi", body: "Body" }, { domain: "sent.com", state: "sent", at: "2026-12-01", subject: "s", body: "b", sentAt: "2026-12-01T00:00:00.000Z" }],
    brain: { mems: [{ id: "m1", text: "Old fact", origin: "website", status: "active", pinned: false, user_edited: false, evidence: [{ source: "Your website", count: 1, detail: "fernway.io/about" }] },
      { id: "m2", text: "Pinned fact", origin: "website", status: "active", pinned: true, user_edited: false, evidence: [{ source: "Your website", count: 1, detail: "fernway.io/pricing" }] },
      { id: "m3", text: "New", status: "active", supersedes: "m4", sourceId: "k1", review: true, pending: true, conflict: "x" }, { id: "m4", text: "Older", status: "outdated", valid_to: "2026-12-01" }] },
    knowledge: [{ id: "k1", kind: "doc", readyAt: T - 1000 }, { id: "k2", kind: "link", readyAt: T - 1000 }],
    inviteLinks: [{ id: "il1", card: "member", access: { search: "edit" }, expiresAt: T + 86400000 }, { id: "il2", card: "admin", expiresAt: T - 1 }],
    siteRead: { domain: "fernway.io", steps: [], status: "done", market: { country: "United States", language: "English", confidence: "medium", signals: [] } },
    onboard: { goalKind: "meetings", answers: { search: { pace: 8 } }, reviewers: { search: "ana@fernway.io" } },
    pageChecks: [{ id: "pc1", url: "/blog/x", keyword: "x", state: "done" }],
    shares: [],
    removedCompetitor: { c: { domain: "old.com", why: "x", on: true }, i: 1, at: T - 100 },
  };
  const bases: Record<string, unknown> = {
    base,
    fresh: initial(),
    idle: { ...base, jobs: {}, pending: [], competitors: base.competitors.slice(0, 2), pages: base.pages.filter((p) => !["pr", "po", "pm", "pw", "pch"].includes(p.id as string)).map((p) => ({ ...p, go: false, startOn: undefined })) },
    noclaude: { ...base, connections: { ...base.connections, claude: false } },
    webflow: { ...base, connections: { ...base.connections, publish: { kind: "webflow", site: "Fernway", collection: "Blog" } } },
    nopublish: { ...base, connections: { ...base.connections, publish: null }, checks: { outline: false } },
    discovering: { ...base, discovery: "running", discoveryStep: 0, discoveryAt: T - 2000, jobs: {} },
  };

  const cases: Case[] = [];
  const add = (name: string, steps: Step[], baseName = "base") => cases.push({ name, base: baseName, steps });
  // ---- setup
  add("reset", [["reset", []]]);
  add("startWithWebsite", [["startWithWebsite", ["acme.com"]]], "fresh");
  add("startWithWebsite managed", [["startWithWebsite", ["acme.com", true]]]);
  add("rereadSite", [["rereadSite", ["fernway.io"]]]);
  add("siteReadOffline", [["siteReadOffline", ["fernway.io"]]]);
  const job = (status: string, sell: string, comp: string) => ({ id: "sr1", domain: "acme.com", status, steps: [{ key: "sell", state: sell }, { key: "competitors", state: comp }],
    result: { company: "Acme", pitch: "We sell", offerings: [{ name: "One" }], buyers: "CFOs", market: { country: "Canada", language: "French" }, tone: "Warm", proof: [{ text: "100 customers" }], competitors: [{ domain: "x.com", why: "same" }], pages: [1, 2, 3] } });
  add("applySiteRead running", [["applySiteRead", [job("running", "running", "todo")]]], "fresh");
  add("applySiteRead done", [["startWithWebsite", ["acme.com"]], ["applySiteRead", [job("done", "done", "done")]]], "fresh");
  add("applySiteRead failed", [["applySiteRead", [{ id: "sr2", domain: "bad.com", status: "failed", steps: [], result: {}, error: "Couldn't read" }]]], "fresh");
  add("setMarket", [["setMarket", ["Canada", "French"]], ["setMarket", ["Germany"]]]);
  add("setMarket fresh", [["setMarket", ["Canada"]]], "fresh");
  add("setCompetitorMarket", [["setCompetitorMarket", ["Canada"]], ["setCompetitorMarket", ["United States"]]]);
  add("setMarkets", [["setMarkets", [["Canada", "United States", "", "Canada", "UK", "Germany", "France", "Spain"]]]]);
  add("setSiteCompetitors", [["toggleCompetitor", ["juro.com"]], ["setSiteCompetitors", [[{ domain: "new.com", why: "n" }, { domain: "ironclad.com", why: "again" }, { domain: "juro.com", why: "j" }]]]]);
  add("applySiteChange", [["applySiteChange", [{ id: "sc1", at: "2026-12-21T10:00:00.000Z", facts: [{ url: "https://fernway.io/about", text: "New about" }, { url: "https://fernway.io/pricing", text: "New price" }, { url: "https://fernway.io/new", text: "Brand new" }] }]], ["applySiteChange", [{ id: "sc1", at: "x", facts: [] }]]]);
  add("dismissSiteChange", [["applySiteChange", [{ id: "sc1", at: "2026-12-21T10:00:00.000Z", facts: [] }]], ["dismissSiteChange", ["sc1"]]]);
  add("brainFromSite", [["brainFromSite", [[{ id: "w1", text: "From site", origin: "website" }]]]]);
  add("setOnboard", [["setOnboard", [{ agents: ["search"], ai: true }]], ["setOnboardAnswer", ["search", { pace: 12 }]]]);
  add("adoptCompany", [["adoptCompany", [{ name: "Acme", site: "https://www.acme.com/about", pitch: "p", buyers: "b" }]]], "fresh");
  add("adoptCompany has site", [["adoptCompany", [{ name: "Acme", site: "acme.com", pitch: "p", buyers: "b" }]]]);
  add("finishOnboarding", [["finishOnboarding", []]]);
  add("finishOnboarding fresh", [["finishOnboarding", []]], "fresh");
  add("editContext", [["editContext", [{ company: "Fernway Inc", voice: "Bold", newKey: 1 }]]]);
  add("goSetup", [["goSetup", ["competitors"]]]);
  add("connect", [["connect", ["searchConsole", false]], ["connect", ["claude", true]]]);
  add("syncConnected", [["syncConnected", ["claude", false]], ["syncConnected", ["searchConsole", true]]]);
  add("setPublish", [["setPublish", [{ kind: "wordpress", site: "x" }]], ["setPublish", [null]]]);
  add("setPublishTarget github found", [["setPublishTarget", [{ kind: "github", found: true, repo: "a/b", folder: "content/posts", branch: "dev", frontMatter: {} }]]]);
  add("setPublishTarget github not found", [["setPublishTarget", [{ kind: "github", found: false, repo: "a/c", branch: "main" }]]]);
  add("setPublishTarget webflow", [["setPublishTarget", [{ kind: "webflow", found: true, siteName: "Site", collectionName: "Posts" }]]]);
  add("setTool", [["setTool", ["hubspot", { as: "me", at: "2026-12-01" }, { gsc: null }]], ["setTool", ["gsc", null, { hubspot: { as: "x", at: "y" } }]]]);
  add("setPendingDisconnect", [["setPendingDisconnect", ["gsc", "2026-12-30"]], ["setPendingDisconnect", ["x", "y"]], ["setPendingDisconnect", ["gsc"]]]);
  add("removeCompetitor undo", [["removeCompetitor", ["juro.com"]], ["removeCompetitor", ["nope.com"]], ["undoRemoveCompetitor", []]]);
  add("markCompetitorsRead", [["markCompetitorsRead", [["ironclad.com", "juro.com"]]]]);
  add("toggleCompetitor", [["toggleCompetitor", ["juro.com"]], ["toggleCompetitor", ["ironclad.com"]]]);
  add("addCompetitor", [["addCompetitor", ["not a site"]], ["addCompetitor", ["https://www.fernway.io/x"]], ["addCompetitor", ["ironclad.com"]], ["addCompetitor", ["JURO.com"]], ["addCompetitor", ["https://new.io/a"]]]);
  add("addCompetitor full", [...Array.from({ length: 8 }, (_, i) => ["addCompetitor", [`c${i}.com`]] as Step), ["addCompetitor", ["over.com"]]]);
  add("retryCompetitor", [["retryCompetitor", ["failco.com"]]]);
  add("prompts", [["setPrompt", ["pr1", "best clm"]], ["addPrompt", ["  new question  ", "suggested"]], ["addPrompt", ["NEW QUESTION"]], ["addPrompt", [""]], ["editPrompt", ["pr1", "edited"]], ["editPrompt", ["pr1", "edited"]], ["removePrompt", ["nope"]]]);
  add("addPrompt first", [["addPrompt", ["first one"]]], "fresh");
  add("trackKeyword", [["trackKeyword", ["Contract AI", 300]], ["trackKeyword", ["contract ai"]], ["trackKeyword", [" "]], ["trackKeyword", ["Other"]], ["untrackKeyword", ["CONTRACT AI"]]]);
  add("setAiEngines", [["setAiEngines", [["Gemini", "ChatGPT", "Bing"]]], ["setAiEngines", [["Nope"]]]]);
  add("setCadence", [["setCadence", [8]]]);
  add("setCadence 21", [["setCadence", [21]]]);
  add("setCadence 1", [["setCadence", [1]]]);
  add("finishSetup", [["finishSetup", []]], "fresh");
  // ---- plan
  add("notRelevant", [["notRelevant", [["c1", "c2", "idea one"]]], ["notRelevant", [["idea one", "idea two"]]], ["relevantAgain", ["c1"]], ["relevantAgain", ["idea one"]]]);
  add("closePlanSources", [["closePlanSources", []]]);
  add("setKwStep toggleTopic", [["setKwStep", ["pages"]], ["toggleTopic", ["t-renewals"]], ["toggleTopic", ["t-renewals"]]]);
  add("addTopic", [["addTopic", ["  Clause library "]]]);
  add("addFromCompetitor", [["addFromCompetitor", ["ironclad alternative", "t-templates", 500, 30, "ironclad.com", 3, 2]], ["addFromCompetitor", ["contract templates", "t", 1, 1, "x", 1, 1]], ["addFromCompetitor", ["low fit", "t-x", 10, 5, "juro.com", 9, 1]]]);
  add("tick changeMain split merge", [["tick", ["c1"]], ["tick", ["c2"]], ["changeMain", ["c1", "renewal reminder"]], ["split", ["c4", "contract template"]], ["merge", ["c3", "c1"]]]);
  add("addOwnKeyword notFor bringBack", [["addOwnKeyword", ["  How to renew "]], ["addOwnKeyword", [""]], ["notFor", ["c4", "too broad", true]], ["notFor", ["c1", "", true]], ["bringBack", ["c4"]]]);
  add("keyword notes", [["addKeywordNote", ["note one"]], ["addKeywordNote", ["about it", "c1"]], ["removeKeywordNote", ["kn4"]], ["sendKeywordNotes", []], ["answerKeywordNote", ["kn2", "guides please"]], ["answerKeywordNote", ["kn3", "yes"]], ["noteOk", ["kn1"]], ["noteOk", ["n2"]], ["makeRule", ["we don't sell this"]], ["makeRule", ["Not for us: redlining"]]]);
  add("newContent", [["newContent", [{ keyword: " Contract Renewal Reminders ", template: "How-to guide", folder: "", instructions: "Be brief", sourceUrls: ["https://a.com", ""], selfWrite: false, market: { country: "Canada", language: "English" } }]], ["newContent", [{ keyword: "brand new", template: "Explainer", selfWrite: true, market: { country: "United States", language: "English" }, from: "from the chat" }]]]);
  add("candidateIds", [["candidateIds", [["Contract Templates ", "nope", "renewal tracking"]]]]);
  add("planKeywords", [["planKeywords", [["c1", "c4", "nope"]]]]);
  add("planKeywords one", [["planKeywords", [["c4"]]]]);
  add("newContent names a competitor", [["newContent", [{ keyword: "ironclad alternatives", template: "x", instructions: "Compare us with Juro. Never mention Failco.", selfWrite: false }]]]);
  add("planKeywords taken", [["newContent", [{ keyword: "contract templates", template: "x", selfWrite: false }]], ["addOwnKeyword", ["contract template"]], ["planKeywords", [["c4"]]]]);
  add("planIdea", [["planIdea", ["ironclad pricing", "t-templates", 400, 25, "ironclad.com", 2, 3]]]);
  add("approveKeywords", [["approveKeywords", []]]);
  add("move", [["move", ["pq1", 1]], ["move", ["pq1", 1]], ["move", ["pq1", 1]], ["move", ["pq2", -1]]]);
  add("doNext", [["doNext", ["pq3"]]]);
  add("findKeywordIdeas setMode setCheck", [["findKeywordIdeas", []], ["setMode", ["manual"]], ["setMode", ["auto"]], ["setCheck", ["outline", false]]]);
  add("startPage startOn", [["startPage", ["pq1"]], ["startPage", ["pq2"]], ["startOn", ["pq1", "2027-01-05"]], ["startOn", ["pq3", ""]]]);
  add("backToIdeas", [["backToIdeas", ["pq1"]], ["backToIdeas", ["pprop"]], ["backToIdeas", ["prv"]]]);
  add("addOwn", [["addOwn", ["  Idea Only ", { plan: false }]], ["addOwn", ["planned idea", { plan: true, startOn: "2027-01-10", selfWrite: true }]], ["addOwn", ["contract templates", { plan: true }]], ["addOwn", ["  ", { plan: true }]]]);
  add("importPlan", [["importPlan", [[
    { keyword: "Blog One", type: "blog", title: "Blog One title", url: "", notes: "", outline: ["Intro", "Steps"], date: "2027-02-01", source: "Sheet" },
    { keyword: "pillar hub", type: "pillar", title: "", url: "https://www.fernway.io/guides/hub/", notes: "n", outline: [] },
    { keyword: "acme case", type: "case_study", title: "Acme", url: "", notes: "short", outline: [], keywordGuessed: true },
    { keyword: "ironclad vs fernway", type: "comparison", title: "Ironclad vs Fernway", url: "https://other.com/x", notes: "", outline: [] },
    { keyword: "post it", type: "social", title: "", url: "", notes: "", outline: [], keywordGuessed: true },
    { keyword: "", type: "blog", title: "", url: "", notes: "", outline: [] },
    { keyword: "contract renewal reminders", type: "white_paper", title: "", url: "/x/", notes: "", outline: [] },
  ], 2]]]);
  add("importPlan none", [["importPlan", [[], 3]]]);
  add("setDownload addPageNotes doneNeed", [["setDownload", ["pq1", { pdf: "a.pdf", page: "/dl" }]], ["addPageNotes", ["pq1", "  first "]], ["addPageNotes", ["pq1", "second"]], ["addPageNotes", ["pq1", " "]], ["doneNeed", ["pq1", "The customer's yes before publishing"]]]);
  add("approveBrief", [["approveBrief", ["po", "Ana"]], ["approveBrief", ["pm"]], ["approveBrief", ["pq1"]]]);
  add("approveBrief asked", [["approveBrief", ["prv", "ana@fernway.io"]]]);
  add("approveBrief noclaude", [["approveBrief", ["po"]]], "noclaude");
  add("pausePage removePage bringBackPage", [["pausePage", ["pq1"]], ["pausePage", ["pq1"]], ["removePage", ["pq2"]], ["bringBackPage", ["pq2"]]]);
  add("editQueuedKeyword mergePages", [["editQueuedKeyword", ["po", " new main "]], ["editQueuedKeyword", ["po", " "]], ["mergePages", ["pq1", "pq2"]]]);
  add("approveProposed rejectProposed", [["approveProposed", ["pprop"]], ["rejectProposed", ["pq1"]]]);
  add("pauseAll removeRule", [["pauseAll", [true]], ["removeRule", ["Not for us: redlining"]]]);
  // ---- workspace
  add("toasts", [["setNewSearch", [true]], ["notify", ["Hello", "/x"]], ["notify", ["Bye"]], ["clearToast", []]]);
  add("watch", [["setWatch", [{ email: false }]], ["dismissChange", ["ch1"]], ["dismissChange", ["ch2"]], ["undismissChange", ["ch1"]]]);
  add("shareIt", [["shareIt", ["ppub"]], ["shareIt", ["ppub"]], ["shareCoverage", [{ key: "cov1", title: "Story", outlet: "TechNews", url: "https://t.com/s" }]]]);
  add("repurpose", [["startRepurpose", ["pclean"]], ["editRepurpose", ["pclean", "li-post", "Edited"]], ["markRepurpose", ["pclean", "li-post", "sent", "post1", "https://x", "Buffer"]], ["markRepurpose", ["pclean", "video", "copied"]],
    ["setRepurpose", ["pclean", "video", { text: "v", writing: false }]], ["addRepurpose", ["pclean", "ads"]], ["addRepurpose", ["pclean", "x-thread"]], ["removeRepurpose", ["pclean", "li-post"]], ["removeRepurpose", ["pclean", "video"]], ["remakeRepurpose", ["pclean", "ads"]]]);
  add("shares", [["shareIt", ["ppub"]], ["editShare", ["abcd12340", "New text"]], ["markShared", ["abcd12341"]], ["markDone", ["ppub"]]]);
  add("outreach", [["draftOutreach", ["new.com", "Juro", { page: "/blog/x" }]], ["draftOutreach", ["list.com", "Ironclad"]], ["draftOutreach", ["list.com", "Ironclad", { again: true, from: "pr" }]], ["draftOutreach", ["sent.com", "X"]],
    ["editOutreach", ["new.com", "Body!"]], ["markOutreachSent", ["new.com"]], ["unmarkOutreachSent", ["new.com"]], ["dropOutreach", ["sent.com"]], ["dropOutreach", ["new.com"]]]);
  add("outreach fresh", [["draftOutreach", ["new.com", "Juro"]]], "fresh");
  add("team", [["invite", ["c@x.com", "Member"]], ["invite", ["d@x.com", "Admin"]], ["invite", ["c@x.com", "Admin"]], ["setRole", ["d@x.com", "Member"]], ["setRole", ["you", "Member"]], ["setAccess", ["c@x.com", "social", "approve"]],
    ["inviteCard", ["e@x.com", "member", { search: "view" }, "Eve"]], ["inviteCard", ["f@x.com", "admin", { search: "view" }]], ["cancelInvite", ["c@x.com"]], ["resendInvite", ["d@x.com"]], ["setMemberCard", ["e@x.com", "admin"]], ["setMemberCard", ["d@x.com", "member", { search: "edit" }]],
    ["setDomainJoin", [true, "x.com"]], ["setViewAs", ["d@x.com"]], ["removeMember", ["d@x.com"]], ["removeMember", ["you"]]]);
  add("team fresh", [["invite", ["c@x.com", "Member", { search: "approve" }]], ["inviteCard", ["e@x.com", "member"]]], "fresh");
  add("invite links", [["addInviteLink", [{ id: "il3", card: "member", expiresAt: T + 1000 }]], ["revokeInviteLink", ["il1"]], ["acceptInviteLink", ["il3", "g@x.com", "Gee"]], ["acceptInviteLink", ["il3", "h@x.com", "H"]], ["acceptInviteLink", ["il2", "i@x.com", "I"]]]);
  add("home", [["setHome", [{ goal: "pipeline" }]], ["assignCard", ["card1", "ana@fernway.io"]], ["markSeen", ["home"]], ["advanceWeek", []], ["markSeen", ["search"]], ["replayIntro", []]]);
  add("brain", [["brainSeed", [{ mems: [] }]], ["brainPin", ["m1"]], ["brainEdit", ["m1", " Edited "]], ["brainEdit", ["m2", " "]], ["brainDelete", ["m2"]], ["brainUndoDelete", []], ["brainOk", ["m3"]], ["brainKeepEdited", ["m3", "New"]], ["brainKeepEdited", ["m1", " Kept "]],
    ["brainUsed", ["search"]], ["brainSeen", ["m1"]], ["brainAdd", [{ id: "m9", text: "  added ", status: "active" }]], ["brainAdd", [{ id: "m10", text: " " }]], ["brainKeepConflict", ["m3"]], ["brainUndoReplace", ["m4"]]]);
  add("brain fresh", [["brainSeed", [{ mems: [{ id: "x" }] }]], ["brainAdd", [{ id: "y", text: "t" }]]], "fresh");
  add("knowledge", [["knowSeed", [[]]], ["knowAdd", [{ id: "k3", kind: "doc", readyAt: 0 }]], ["knowKind", ["k3", "link"]], ["knowRemove", ["k1"]], ["knowUndo", []], ["knowRemove", ["nope"]]]);
  add("knowledge fresh", [["knowSeed", [[{ id: "k1" }]]], ["knowRemove", ["k1"]]], "fresh");
  // ---- page
  add("excludeSerp", [["excludeSerp", ["po", "https://a.com/x"]], ["excludeSerp", ["po", "nope"]], ["excludeSerp", ["po", "https://b.com/y"]]]);
  add("answerProof", [["answerProof", ["pq1", "Beta saved 4 hours a week."]], ["answerProof", ["pq2", null]]]);
  add("useProofItem", [["useProofItem", ["pq1", "pf1"]], ["useProofItem", ["pq1", "nope"]]]);
  add("answerExampleFlag", [["answerExampleFlag", ["prv", "f3", "  Beta saved 4 hours.  "]]]);
  add("answerExampleFlag again", [["answerExampleFlag", ["pclean", "x", "Acme saw it work"]]]);
  add("removePlaceholder", [["removePlaceholder", ["prv", "f3"]], ["removePlaceholder", ["prv", "nope"]]]);
  add("notes", [["addNote", ["prv", "make it shorter", "b5", "It sends"]], ["addNote", ["prv", "general"]], ["removeNote", ["prv", "n2"]], ["sendNotes", ["prv"]], ["sendNotes", ["prv"]], ["reopenNote", ["prv", "n1"]], ["answerNeeds", ["prv", "n1", "drop it"]]]);
  add("forceNote", [["forceNote", ["prv", "n1"]], ["forceNote", ["prv", "nope"]]]);
  add("flags", [["fixFlag", ["prv", "f1"]], ["dismissFlag", ["prv", "f2", "fine as is"]], ["fixFlag", ["prv", "nope"]]]);
  add("fixFlag unsourced", [["fixFlag", ["prv", "f2"]], ["editBlock", ["prv", "b5", "Now 77 things. Then more."]], ["fixFlag", ["prv", "f1"]]]);
  add("editBlock", [["editBlock", ["prv", "b5", "New text"]], ["editBlock", ["prv", "b5", "New text"]], ["editBlock", ["prv", "nope", "x"]]]);
  add("setBlockImage", [["setBlockImage", ["prv", "b4", { key: "k", alt: "A picture of the product in use by a small team at a desk with laptops", by: "made" }]], ["setBlockImage", ["prv", "b4", null]]]);
  add("restoreVersion", [["restoreVersion", ["prv", 1]], ["restoreVersion", ["prv", 9]]]);
  add("changeAngle setMeta pickTitle", [["changeAngle", ["prv", "Bold"]], ["setMeta", ["prv", "New meta"]], ["pickTitle", ["prv", "Another"]], ["changeAngle", ["pq1", "x"]], ["setMeta", ["pq1", "x"]], ["pickTitle", ["pq1", "x"]]]);
  add("linkIn", [["linkIn", ["prv", 0, false]], ["linkIn", ["prv", 3, true]]]);
  add("askTeammate", [["askTeammate", ["prv", "draft", " Ana@Fernway.io ", "you"]], ["askTeammate", ["po", "outline", "bo@fernway.io"]], ["askTeammate", ["po", "outline", "nobody"]], ["askTeammate", ["nope", "outline", "a@b.c"]]]);
  add("cancelAsk", [["cancelAsk", ["prv"]], ["cancelAsk", ["po"]]]);
  add("pickMeaning top", [["pickMeaning", ["pm", "go-to-market"]]]);
  add("pickMeaning other", [["pickMeaning", ["pm", "Google Tag Manager"]], ["pickMeaning", ["po", "x"]]]);
  add("writeYourself confirmReplace", [["writeYourself", ["pq1"]], ["confirmReplace", ["pimp", true]], ["confirmReplace", ["pimp", false]], ["confirmReplace", ["pq1", true]]]);
  add("approvePage red", [["approvePage", ["prv"]]]);
  add("approvePage improve", [["approvePage", ["pimp"]]]);
  add("approvePage github", [["approvePage", ["pclean", "Ana"]]]);
  add("approvePage leftovers", [["fixFlag", ["prv", "f1"]], ["removePlaceholder", ["prv", "f3"]], ["editBlock", ["prv", "b5", "New paragraph."]], ["approvePage", ["prv"]]]);
  add("approvePage replaced", [["confirmReplace", ["pimp", true]], ["approvePage", ["pimp"]]], "nopublish");
  add("approvePage webflow", [["approvePage", ["pclean"]], ["publishAgain", ["pclean"]], ["publishToSite", ["pclean"]]], "webflow");
  add("publishAgain", [["publishAgain", ["pap"]], ["publishToSite", ["pap"]], ["publishAgain", ["pq1"]]]);
  add("approvePage short", [["fixFlag", ["prv", "f1"]], ["removePlaceholder", ["prv", "f3"]], ["editBlock", ["prv", "b5", "short"]], ["approvePage", ["prv"]]]);
  add("exported switchToExport", [["exported", ["pclean"]], ["exported", ["pap"]], ["switchToExport", ["ppr"]]]);
  add("markLive", [["markLive", ["pap", "https://fernway.io/blog/pap"]], ["markLive", ["pq1", "https://x"]]]);
  add("approveAsDownload", [["approveAsDownload", ["pclean", "Ana"]], ["approveAsDownload", ["prv"]]]);
  add("prMerged refreshPage", [["prMerged", ["ppr"]], ["refreshPage", ["ppub"]]]);
  add("prMerged nopublish", [["prMerged", ["ppr"]]], "nopublish");
  add("notifs", [["setReviewSeen", ["prv"]], ["readAll", []]]);
  add("advanceWeek", [["advanceWeek", []], ["advanceWeek", []]]);
  add("editor", [["setBasis", ["prv", 3]], ["insertBlock", ["prv", "b2", "p", "Inserted"]], ["insertBlock", ["prv", "nope", "h2", "At top"]], ["okCompetitors", ["prv", ["Ironclad", "Juro"]]], ["okCompetitors", ["prv", ["IRONCLAD"]]],
    ["setBlockKind", ["prv", "b5", "h2"]], ["setBlockKind", ["prv", "b1", "p"]], ["setBlockKind", ["prv", "b5", "h2"]], ["deleteBlock", ["prv", "b5"]], ["deleteBlock", ["prv", "b1"]]]);
  add("applyEdits", [["applyEdits", ["prv", [{ blockId: "b4", text: "How it really works" }, { blockId: "nope", text: "x" }], "headings"]], ["applyEdits", ["prv", [], "none"]], ["applyEdits", ["prv", [{ blockId: "b4", text: "How it really works" }], "same"]]]);
  add("links", [["placeLinks", ["prv", ["/blog/old-post"]]], ["unplaceLink", ["prv", "/blog/old-post"]], ["placeLinks", ["pq1", ["x"]]]]);
  add("links placed", [["editBlock", ["prv", "b4", "see the old post"]], ["placeLinks", ["prv", ["/blog/old-post", "/x"]]]]);
  add("share", [["share", ["prv"]], ["share", ["prv"]], ["sharePageCheck", ["pc1"]], ["sharePageCheck", ["pc1"]]]);
  add("runPageCheck", [["runPageCheck", ["https://www.fernway.io/blog/x/", " Contract X "]], ["runPageCheck", ["fernway.io", "home"]], ["runPageCheck", ["/a/b", "ab", "pc1"]], ["runPageCheck", ["blog", "b", "nope"]]]);
  add("runTool", [["runTool", ["serp", "contract software"]], ["runTool", ["keywords", "x"]], ["runTool", ["serp", "contract software"]]]);
  add("setGoal setAuditPages addCandidate", [["setGoal", [20, 3, 1000]], ["setGoal", [0, 1, 0]], ["setAuditPages", [[{ url: "/a" }], "Dec 21"]], ["addCandidate", [{ id: "cx", keyword: "new kw", volume: 10, inPlan: true, why: "" }]], ["addCandidate", [{ id: "cy", keyword: "new kw" }]]]);
  add("runAudit", [["runAudit", []]]);
  add("runAudit nosite", [["runAudit", []]], "fresh");
  add("setAuditChoice", [["setAuditChoice", ["/blog/a", { toggle: "Title" }]], ["setAuditChoice", ["/blog/a", { toggle: "Meta", notes: "n", skipped: true }]], ["setAuditChoice", ["/blog/a", { toggle: "Title" }]]]);
  add("improveFromAudit article", [["improveFromAudit", ["/blog/contract-checklist", false, { changes: ["Title", "Intro"], notes: " keep tone " }]], ["improveFromAudit", ["/blog/contract-checklist", false, { changes: ["Only"], notes: "" }]]]);
  add("improveFromAudit open", [["improveFromAudit", ["/blog/contract-checklist", true]]], "idle");
  add("improveFromAudit service", [["improveFromAudit", ["/pricing"]], ["improveFromAudit", ["/pricing", true]], ["improveFromAudit", ["/nope"]], ["improveFromAudit", ["/blog/unscored"]]]);
  add("improveFromAudit picked page", [["improveFromAudit", ["/pricing", true, undefined, true]], ["improveFromAudit", ["/pricing", false, undefined, true]]], "idle");
  cases.push({ name: "improveFromAudit picked page new", patch: { pages: [] }, steps: [["improveFromAudit", ["/pricing", false, { changes: ["Title"], notes: "" }, true]]] });
  add("improveFromAudit service open", [["improveFromAudit", ["/pricing", true]]], "idle");
  add("outline edits", [["outlineMove", ["prv", 0, 1]], ["outlineMove", ["prv", 0, -1]], ["outlineRename", ["prv", 0, "Renamed"]], ["outlineRename", ["prv", 0, "Again"]], ["outlineRename", ["prv", 0, " "]], ["outlineAdd", ["prv", "Pricing", ""]], ["outlineAdd", ["prv", "Pricing", "x"]], ["outlineRemove", ["prv", 0]], ["outlineRemove", ["prv", 9]]]);
  add("importContent", [["importContent", [{ keyword: " Contract Templates ", market: { country: "Canada", language: "English" }, folder: "blog", title: "", meta: " m ", blocks: [{ id: "i1", kind: "h1", text: "Own title" }, { id: "i2", kind: "h2", text: "Part" }, { id: "i3", kind: "p", text: "one two three" }], from: "link", name: "https://x.com/post", costUsd: 0.0123 }]],
    ["importContent", [{ keyword: "pasted", title: "T", meta: "", blocks: [{ id: "j1", kind: "p", text: "a b" }], from: "paste" }]]]);
  add("checkTop setTitle", [["importContent", [{ keyword: "pasted", title: "T", meta: "", blocks: [{ id: "j1", kind: "h1", text: "T" }], from: "file", costUsd: 2.5 }]], ["checkTop", ["abcd12300"]], ["checkTop", ["abcd12300"]], ["setTitle", ["abcd12300", "New T"]], ["checkTop", ["nope"]]]);
  add("prStatus merged", [["prStatus", ["ppr", "merged"]], ["prStatus", ["ppr", "closed"]]]);
  add("prStatus closed", [["prStatus", ["ppr", "closed"]], ["prStatus", ["pq1", "merged"]]]);
  add("recheckAfterMerge", [["recheckAfterMerge", ["pap"]], ["recheckAfterMerge", ["pap"]]]);
  add("stops", [["dismissStop", ["st1"]], ["addMoney", []]]);
  // ---- crashes (the app throws: 500)
  add("crash missing page", [["startPage", ["nope"]]]);
  add("crash no version", [["approvePage", ["pq1"]]]);

  // ---- the clock
  const res = (o: Record<string, unknown>) => o;
  cases.push({ name: "tick idle", base: "idle", tick: [[]] });
  cases.push({ name: "tick base", base: "base", tick: [[]] });
  cases.push({ name: "tick noclaude", base: "noclaude", tick: [[]] });
  cases.push({ name: "tick discovering", base: "discovering", tick: [[]] });
  cases.push({ name: "tick fresh", base: "fresh", tick: [[]] });
  cases.push({ name: "tick paused", base: "base", patch: { paused: true }, tick: [[]] });
  cases.push({ name: "tick results", base: "base", tick: [[
    res({ id: "sj_r", kind: "research", ref: "pr", status: "done", result: { research: research({ serp: [{ url: "u", words: 5 }] }), sources: { steps: [{ tool: "x" }] } }, costUsd: 0.04 }),
    res({ id: "sj_d", kind: "draft", ref: "pw", status: "done", result: { blocks: [{ id: "d1", kind: "h1", text: "T" }, { id: "d2", kind: "p", text: "Bad 99" }, { id: "d3", kind: "h2", text: "FAQ" }], flags: [{ id: "g1", level: "red", blockId: "d2", kind: "No source", fix: "Good", state: "open" }, { id: "g2", level: "amber", blockId: "zz", kind: "x", state: "open" }], facts: ["m1"] } }),
    res({ id: "sj_v", kind: "revise", ref: "pch", status: "done", result: { blocks: [{ id: "v1", kind: "p", text: "Simpler" }], replies: [{ id: "n3", status: "changed", reply: "Done", rule: true }] } }),
  ]] });
  cases.push({ name: "tick failures", base: "base", tick: [[
    res({ id: "sj_r", kind: "research", ref: "pr", status: "failed", error: "Not enough money in your wallet" }),
    res({ id: "sj_d", kind: "draft", ref: "pw", status: "running" }),
    res({ id: "sj_v", kind: "revise", ref: "pch", status: "waiting_ai", error: "Waiting for your AI" }),
  ]] });
  cases.push({ name: "tick other jobs", base: "base", patch: { jobs: {
    "plan:plan": { id: "j1", kind: "plan", ref: "plan", at: T }, "audit:audit": { id: "j2", kind: "audit", ref: "audit", at: T }, "check_live:pap": { id: "j3", kind: "check_live", ref: "pap", at: T },
    "check_live:ppub": { id: "j4", kind: "check_live", ref: "ppub", at: T }, "page_check:pc1": { id: "j5", kind: "page_check", ref: "pc1", at: T }, "outreach:list.com": { id: "j6", kind: "outreach", ref: "list.com", at: T },
    "outline:po": { id: "j7", kind: "outline", ref: "po", at: T }, "research:pq1": { id: "j8", kind: "research", ref: "pq1", at: T } } }, tick: [[
    res({ id: "j1", kind: "plan", ref: "plan", status: "done", result: { candidates: [{ id: "n1", keyword: "redline contracts", related: [], section: "new" }, { id: "n2", keyword: "no redlining tool", related: [], section: "new" }, { id: "n3", keyword: "fresh idea", related: [], section: "new" }], topics: [{ id: "t1" }], sources: { steps: [] } } }),
    res({ id: "j2", kind: "audit", ref: "audit", status: "done", result: { pages: [{ url: "/a" }], ranAt: "Dec 21" } }),
    res({ id: "j3", kind: "check_live", ref: "pap", status: "done", result: { ok: true, url: "https://fernway.io/blog/pap" } }),
    res({ id: "j4", kind: "check_live", ref: "ppub", status: "done", result: { ok: false } }),
    res({ id: "j5", kind: "page_check", ref: "pc1", status: "done", result: { check: { score: 50 }, sources: { steps: [1] } } }),
    res({ id: "j6", kind: "outreach", ref: "list.com", status: "done", result: { subject: "S", body: "B" } }),
    res({ id: "j7", kind: "outline", ref: "po", status: "done", result: outline({ linksIn: [{ url: "/x" }] }) }),
    res({ id: "j8", kind: "research", ref: "pq1", status: "done", result: research() }),
  ]] });
  cases.push({ name: "tick other failures", base: "base", patch: { jobs: {
    "plan:plan": { id: "j1", kind: "plan", ref: "plan", at: T }, "audit:audit": { id: "j2", kind: "audit", ref: "audit", at: T }, "check_live:pap": { id: "j3", kind: "check_live", ref: "pap", at: T },
    "page_check:pc1": { id: "j5", kind: "page_check", ref: "pc1", at: T }, "outreach:list.com": { id: "j6", kind: "outreach", ref: "list.com", at: T }, "outline:pm": { id: "j7", kind: "outline", ref: "pm", at: T - 700000 } } }, tick: [[
    res({ id: "j1", kind: "plan", ref: "plan", status: "failed", error: "Not enough credit" }),
    res({ id: "j2", kind: "audit", ref: "audit", status: "failed", error: "Connect Search Console first" }),
    res({ id: "j3", kind: "check_live", ref: "pap", status: "failed" }),
    res({ id: "j5", kind: "page_check", ref: "pc1", status: "failed", error: "Bad page" }),
    res({ id: "j6", kind: "outreach", ref: "list.com", status: "waiting_ai" }),
    res({ id: "j7", kind: "outline", ref: "pm", status: "queued" }),
  ]] });
  cases.push({ name: "tick self write", base: "base", patch: { jobs: { "research:pr": { id: "sj_r", kind: "research", ref: "pr", at: T } } }, steps: [["notify", ["x"]]], tick: [[
    res({ id: "sj_r", kind: "research", ref: "pr", status: "done", result: research({ meaning: { term: "GTM", options: [{ label: "a" }, { label: "b" }] } }) }),
  ]] });
  cases.push({ name: "tick twice", base: "idle", steps: [["startPage", ["pq1"]], ["startPage", ["pq2"]], ["startPage", ["pq3"]]], tick: [[], []] });
  cases.push({ name: "tick upgrade", base: "idle", tick: [[]] });
  for (const c of cases.filter((c) => c.tick && c.name.startsWith("tick ")).slice()) cases.push({ ...c, name: `${c.name} · AI on`, ai: true });

  // Each state is kept as what changed from its starting workspace: top-level keys whose value changed (null when
  // gone), and for pages the list of ids with only the changed pages written out.
  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  const diff = (before: Record<string, unknown>, after: Record<string, unknown>) => {
    const d: Record<string, unknown> = {};
    for (const k of new Set([...Object.keys(before), ...Object.keys(after)])) {
      if (same(before[k], after[k])) continue;
      if (k === "pages" && Array.isArray(before[k]) && Array.isArray(after[k])) {
        const was = new Map((before[k] as { id: string }[]).map((p) => [p.id, p]));
        d[k] = { ids: (after[k] as { id: string }[]).map((p) => p.id), changed: (after[k] as { id: string }[]).filter((p) => !same(was.get(p.id), p)) };
      } else d[k] = k in after ? after[k] : null;
    }
    return d;
  };
  const out: unknown[] = [];
  const startsOf = () => takeServerStarts().map((x) => ({ k: x.k, kind: x.kind, ref: x.ref, input: JSON.parse(JSON.stringify(x.input ?? null)) }));
  for (const c of cases) {
    cur = T;
    const doc = JSON.parse(JSON.stringify({ ...(bases[c.base ?? "base"] as object), ...(c.patch ?? {}) }));
    await setWriter(c.ai ? "claude" : null);
    store.load();
    store.replace(doc);
    takeServerStarts();
    const results: unknown[] = []; const starts: unknown[] = [];
    let error: string | undefined;
    try {
      (c.steps ?? []).forEach(([name, args], i) => {
        const r = withSeed(`abcd123${i}`, () => (act as unknown as Record<string, (...a: unknown[]) => unknown>)[name]!(...JSON.parse(JSON.stringify(args))));
        // The answer as the server sends it ({ result }): undefined drops out, kept here as "(undefined)".
        results.push(r instanceof Promise ? "(promise)" : r === undefined ? "(undefined)" : JSON.parse(JSON.stringify(r)));
        starts.push(startsOf());
      });
      (c.tick ?? []).forEach((r, i) => {
        cur = T + i * 1000;
        withSeed(`tick${i}`, () => { store.set((s) => serverSettle(s, r as never)); engineTick(); });
        starts.push(startsOf());
      });
    } catch (e) { error = (e as Error).message; }
    // The state as the step leaves it (an async step's later half lands after this, as it does after the server's save).
    out.push({ name: c.name, ai: c.ai ?? false, base: c.base ?? "base", patch: c.patch ?? null, steps: c.steps ?? [], tick: c.tick ?? [], results, starts, error: error ?? null, state: error ? null : diff(doc, JSON.parse(JSON.stringify(store.get()))) });
    await new Promise((r) => setTimeout(r, 0));
  }
  const offset = -new RealDate(T).getTimezoneOffset() * 60;
  process.stdout.write(JSON.stringify({ now: T, offset, bases, cases: out }));
}
main().catch((e) => { console.error(e); process.exit(1); });
