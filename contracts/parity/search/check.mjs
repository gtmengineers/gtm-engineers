// Search & AI answers: its views, tables, item pages and tools, its actions (track, prompts, run, the write
// flow), chief.delegate asks routed to them, and every job kind run to the end.
//
// Intended differences (app bugs not copied):
// - search.tool.keywords and search.tool.serp: the app's web server can't read its recorded answers
//   (`import.meta.dirname` is undefined in the Next bundle), so both answer 500; Rust answers the tables.
// - search.pages `toOptimize`: the screen says "N to optimize", but the app counted cells equal to "Optimize", a word
//   no cell has (they say "Needs work"), so it was always 0. Rust counts the pages that need work. Seen in search.pages.
// - search.aiAnswers brand: the app put the brand into a RegExp unescaped ("Fernway+" matched "Fernway"). Rust matches
//   it as written, whole words, any case. Seen in the aiAnswers job, the prompt records, named_week and search.ai.
// - search.aiAnswers with no site: the app matched every cited page against "" (all "Cited"); Rust says not cited.
//   (Not pressed here: the seed has a site.)
// - search.track with one keyword in two casings: the app wrote both rows under one key in one upsert, which Postgres
//   refuses (500). Rust keeps the last one typed. Seen in the "Mixed Case KW" press and the tracked records.
// - /api/t ids: the app decodes the id twice (Next, then decodeURIComponent); Rust once. Only ids with "%" differ.
// - search.act readCompetitorsLive: the app's server run sent its request to a relative address only a browser can
//   reach, so the step answered "Couldn't start that" and the "running" it should have saved was lost. Rust asks for
//   the read itself (one job key with the tab's own request) and saves it. Not pressed (it starts a paid read).
// - search.act askTeammate and publishing: the same relative requests; the part after them landed after the save or
//   never. Rust saves what the step does before them (as the app's save did) and leaves the email/publish to their own
//   routes, which the tab calls.
// - The engine's clock on the server: the app's run read the tab's AI status, which the server never has, so every
//   tick switched "your AI is connected" off and pages waiting for it never moved. Rust keeps the flag the screens set.
// search.act's steps themselves are checked one by one against the app's own engine in
// crates/areas/src/b/search_act (golden.ts → golden.json, 175 cases); the presses here check the doorway: the
// answer, the saved workspace and the screens' view.
export const people = { e: "editor3b@example.com", v: "viewer3b@example.com" };
export const kinds = ["search.%"];
export const rustTasks = ["b_run", "b_search_tick"];
// Fresh prompt ids are `p` + the time in base 36 + a number; times in answers are when each side ran.
export const norm = (s) => s
  .replace(/"p(?=[0-9a-z]*[0-9])[0-9a-z]{9,11}"/g, '"p<id>"')
  .replace(/\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:?\d{2})/g, "<time>")
  // The engine's times (ms) and stamps ("Dec 21, 8:30 PM") are when each side ran.
  .replace(/(?<![0-9."])1[0-9]{12}(?![0-9."])/g, '"<ms>"')
  .replace(/[A-Z][a-z]{2} \d{1,2}, \d{1,2}:\d{2}\s[AP]M/g, "<stamp>");

const v = (id, q = "") => [`/api/v/${id}${q}`, undefined, undefined, "GET"];
const l = (id, q = "") => [`/api/l/${id}${q}`, undefined, undefined, "GET"];
const t = (kind, id) => [`/api/t/${kind}/${encodeURIComponent(id)}`, undefined, undefined, "GET"];
const VIEWS = ["search.competitors", "search.rankings", "search.rankingsDetail", "search.ai", "search.pages", "search.plan", "search.profile", "search.workspace"];
const LISTS = ["search.tracked", "search.prompts", "search.compRankings", "search.audit"];
const reads = (who = "o") => [
  ...VIEWS.map((id) => [who, ...v(id)]),
  ...LISTS.map((id) => [who, ...l(id)]),
  [who, ...t("search.competitor", "ironclad.com")],
  [who, ...t("search.competitor", "juro.com")],
  [who, ...t("search.competitor", "nobody.example")],
  [who, ...t("search.prompt", "q1")],
  [who, ...t("search.prompt", "zz")],
];

export const presses = () => [
  // Reading: every view, table and page, as each role and signed out.
  ...reads(),
  ["v", ...v("search.ai")],
  ["x", ...v("search.rankings")],
  ["x", ...l("search.tracked")],
  ["x", ...t("search.prompt", "q1")],
  ["o", ...v("search.workspace", "?full=pg1")],
  ["o", ...v("search.workspace", "?full=pg1,pg2,a,b,c")],
  ["o", ...v("search.workspace", "?since=50")],
  ["o", ...v("search.profile", "?since=1")],
  ["o", ...l("search.tracked", "?cursor=1")],
  ["o", ...l("search.prompts", "?cursor=-1")],
  ["o", ...l("search.audit", "?cursor=x")],
  ["o", ...l("search.nope")],
  ["o", ...t("search.nope", "x")],
  ["o", ...v("search.nope")],
  // Tools.
  ["o", "search.tool.keywords", { seed: "  renewal tools " }],
  ["o", "search.tool.keywords", {}],
  ["o", "search.tool.serp", { kw: "clm" }],
  ["e", "search.tool.serp", {}],
  ["o", "search.tool.topicalMap", {}],
  ["o", "search.tool.cannibalisation", {}],
  ["v", "search.tool.cannibalisation", {}],
  // Tracking keywords.
  ["o", "search.track", {}],
  ["o", "search.track", { keywords: ["  ", ""] }],
  ["o", "search.track", { keywords: Array.from({ length: 501 }, (_, i) => `k${i}`) }],
  ["v", "search.track", { keywords: ["x"] }],
  ["e", "search.track", { keywords: ["Redlining Software", " NDA template ", "Clause Library", "brand new kw", "brand new kw", 42], country: "Canada" }],
  ["o", "search.track", { keywords: ["nda template"] }],
  ["o", "search.untrack", {}],
  ["o", "search.untrack", { keywords: ["Brand New KW", "never tracked", "brand new kw"] }],
  ["o", "search.track", { keywords: ["brand new kw"] }],
  // AI prompts.
  ["o", "search.addPrompts", { prompts: [] }],
  ["e", "search.addPrompts", { prompts: ["old prompt", "How do I track contract renewals?", "A brand new prompt", "a brand new prompt", "x".repeat(400)] }],
  ["o", "search.removePrompts", {}],
  ["o", "search.removePrompts", { prompts: ["A BRAND NEW PROMPT", "not there"] }],
  ["o", "search.addPrompts", { prompts: ["a brand new prompt"] }],
  // Runs.
  ["o", "search.run", {}],
  ["o", "search.run", { job: "nope" }],
  ["o", "search.run", { job: "rankCheck" }, "wait"],
  ["o", "search.run", { job: "rankCheck" }, "wait"],
  ["e", "search.run", { job: "aiAnswers" }, "wait"],
  ["o", "search.run", { job: "gscSync" }, "wait"],
  ["o", "search.run", { job: "gscSync" }, "wait"],
  ["o", "search.run", { job: "keywordResearch", seed: "contract tools" }, "wait"],
  ["o", "search.run", { job: "keywordResearch" }, "wait"],
  ["o", "search.readCompetitors", {}, "wait"],
  ["o", "search.readCompetitors", { domains: ["ironclad.com"] }, "wait"],
  ["o", "search.readCompetitors", { domains: ["nobody.example"] }],
  // The write flow.
  ["o", "search.write", {}],
  ["o", "search.write", { id: "pl1", step: "nope" }],
  ["o", "search.write", { id: "pl1", step: "write" }],
  ["o", "search.write", { id: "pl1", step: "approve" }],
  ["o", "search.write", { id: "pl1", step: "publish" }],
  ["e", "search.write", { id: "pl1", step: "plan" }],
  ["o", "search.write", { id: "pl1", step: "plan" }],
  ["o", "search.write", { id: "pl1", step: "write" }, "wait"],
  ["e", "search.write", { id: "pl1", step: "approve" }],
  ["o", "search.write", { id: "pl1", step: "publish" }, "wait"],
  ["o", "search.write", { id: "pl3", step: "approve" }],
  ["o", "search.write", { id: "pl4", step: "publish" }, "wait"],
  ["o", "search.write", { id: "pl5", step: "write" }],
  // The Search engine's steps (search.act), run on the saved workspace.
  ["o", "search.act", { name: "nope", args: [] }],
  ["o", "search.act", {}],
  ["o", "search.act", { name: "setCadence", args: [8], seed: "BAD!" }],
  ["o", "search.act", { name: "setCadence", args: [8], seed: "abc" }],
  ["v", "search.act", { name: "setCadence", args: [8], seed: "abcd" }],
  ["x", "search.act", { name: "setCadence", args: [8], seed: "abcd" }],
  ["o", "search.act", { name: "editContext", args: [{ company: "Fernway", site: "fernway.io", pitch: "Contract software", country: "United States", language: "English" }], seed: "sa01" }],
  ["o", "search.act", { name: "addPrompt", args: ["best clm tools", "suggested"], seed: "sa02" }],
  ["o", "search.act", { name: "addPrompt", args: ["BEST CLM TOOLS"], seed: "sa03" }],
  ["e", "search.act", { name: "trackKeyword", args: ["Contract AI", 300], seed: "sa04" }],
  ["o", "search.act", { name: "addTopic", args: ["  Renewals "], seed: "sa05" }],
  ["o", "search.act", { name: "addOwn", args: ["renewal checklist", { plan: false }], seed: "sa06" }],
  ["o", "search.act", { name: "candidateIds", args: [["Renewal Checklist ", "nope"]], seed: "sa07" }],
  ["o", "search.act", { name: "addOwn", args: ["nda basics", { plan: true, startOn: "2027-01-12" }], seed: "sa08" }],
  ["o", "search.act", { name: "addPageNotes", args: ["sa080", "  keep it short "], seed: "sa09" }],
  ["o", "search.act", { name: "setCadence", args: [8], seed: "sa10" }],
  ["o", "search.act", { name: "notRelevant", args: [["sa060", "idea one"]], seed: "sa11" }],
  ["o", "search.act", { name: "addCompetitor", args: ["not a site"], seed: "sa12" }],
  ["o", "search.act", { name: "invite", args: ["c@x.com", "Member"], seed: "sa13" }],
  ["o", "search.act", { name: "askTeammate", args: ["nope", "draft", "a@b.c"], seed: "sa14" }],
  ["o", "search.act", { name: "dismissStop", args: ["x"] }],
  ["o", "search.act", { name: "startPage", args: ["nope"], seed: "sa15" }],
  ["o", "search.act", { name: "approvePage", args: ["sa080"], seed: "sa16" }],
  // Asks the Chief hands to Search.
  ["o", "chief.delegate", { ask: 'add the prompt "best clm for lawyers"' }],
  ["o", "chief.delegate", { ask: "add the prompt" }],
  ["o", "chief.delegate", { ask: 'stop checking the prompt "best clm for lawyers"' }],
  ["o", "chief.delegate", { ask: 'track "clm pricing" and "clm demo"' }],
  ["o", "chief.delegate", { ask: "stop tracking clm demo" }],
  ["e", "chief.delegate", { ask: "check my rankings" }, "wait"],
  ["o", "chief.delegate", { agent: "search", ask: "keyword ideas for obligations" }, "wait"],
  ["o", "chief.delegate", { ask: "write NDA templates" }, "wait"],
  ["v", "chief.delegate", { ask: 'track "x y"' }],
  // Everything read again after the runs.
  ...reads(),
  // Last, so its extra keyword (the app's 500) doesn't change every read above.
  ["o", "search.track", { keywords: ["Mixed Case KW", "mixed case kw"] }],
];

const day = (s) => `to_char(${s}, 'YYYY-MM-DD')`;
export const tables = {
  records: `select kind, key, doc, sort from wh.records where company_id = '$C' order by kind, key`,
  competitors: `select domain, name, watch, dr, traffic, keywords, links, failed, read_at is not null as read, ${day("read_at at time zone 'America/New_York'")} as day from wh.competitors where company_id = '$C' order by domain`,
  state: `select key, doc, version from company_state where company_id = '$C' order by key`,
  needs: `select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, action, alt_action, done_at is not null as done from needs_attention where company_id = '$C' order by id`,
  jobs: `select kind, why, input, state, progress, note, error, provider, cost_usd::float as cost, attempts, created_by::text from jobs where company_id = '$C' order by created_at, kind, input::text`,
};
