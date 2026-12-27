// ABM's older entry points, Creatives' approvals, the shared table's saved edits, a tool's sign-in start, and the jobs
// they run: LinkedIn ad drafts and their dry-run launch, the rep's email, buying groups, who bids on your name. First
// on a company with the older warehouse ABM records, then (after its ABM document is saved) as a company with its own
// ABM, where the older paths say "Do this in ABM".
export const people = { e: "editor-abm@example.com", v: "viewer-abm@example.com" };
export const kinds = ["abm.%", "ads.%"];
export const rustTasks = ["b_run"];
// Fresh ids made from the clock: an approved creative's, an ABM ask's.
export const norm = (s) => s.replace(/ap-[0-9a-z]{6,10}/g, "ap-<t>").replace(/(ask-[A-Za-z0-9-]+?-q\d)-[0-9a-z]{6,10}/g, "$1-<t>");
const work = (id, choice) => ["o", "frame.decideWork", { id, ...(choice ? { choice } : {}) }, "wait"];
const ownDoc = {
  v: 1, setup: { done: false, step: 1 }, plays: [], asks: [],
  accounts: [{ id: "x1", name: "Xco", domain: "x.co", people: [{ id: "q1", name: "Quinn Q", email: "q@x.co", title: "CFO", role: "Economic buyer" }, { id: "q2", name: "No Mail" }] }],
};
export const presses = () => [
  // The older entry points.
  ["o", "abm.buildAccounts", {}],
  ["e", "abm.importHubspot", { x: 1 }],
  ["o", "abm.uploadAccounts", { csv: "a,b" }],
  ["v", "abm.buildAccounts", {}],
  ["x", "abm.importHubspot", {}],
  // Buying groups: the count, then the job (stand-in people search).
  ["v", "abm.findBuyingGroup", {}],
  ["e", "abm.findBuyingGroup", { accounts: ["a1"] }, "wait"],
  ["o", "abm.findBuyingGroup", { accounts: "a1" }, "wait"],
  ["o", "abm.findBuyingGroup", {}, "wait"],
  // Creatives.
  ["o", "creatives.approve", { what: "creative", ad: { headline: "Contracts, done", intro: "x" }, ratio: "1:1", where: "Meta", kind: "Video" }],
  ["e", "creatives.approve", { what: "creative", ad: "just words" }],
  ["o", "creatives.approve", { what: "creative" }],
  ["o", "creatives.approve", { what: "ideas" }],
  ["o", "creatives.approve", { what: "pictures" }],
  ["o", "creatives.approve", { what: "nope" }],
  ["o", "creatives.approve", null],
  ["v", "creatives.approve", { what: "ideas" }],
  // Tables.
  ["o", "table.save", { table: "outbound.list.old", rows: [{ id: "r2", cells: { a: "2" } }, { id: 5 }, null], removed: ["r1", "r7"], kept: { r2: "Skip", r3: "Maybe" } }],
  ["e", "table.save", { table: "outbound.list.old", cols: [{ id: "a", label: "A" }], kept: ["Keep", "No"], removed: ["r7"] }],
  ["o", "table.save", { table: "abm.list.accounts", rows: [{ id: "n1", cells: {} }] }],
  ["o", "table.save", { table: "frame.list.x" }],
  ["o", "table.save", { table: "outbound.list.1" }],
  ["o", "table.save", {}],
  ["v", "table.save", { table: "outbound.list.old" }],
  // Connections › Connect.
  ["o", "frame.connectTool", { id: "nope" }],
  ["o", "frame.connectTool", {}],
  ["o", "frame.connectTool", { id: "claude" }],
  ["o", "frame.connectTool", { id: "gads" }],
  ["e", "frame.connectTool", { id: "lads" }],
  ["o", "frame.connectTool", { id: "gsc" }],
  ["o", "frame.connectTool", { id: "hubspot" }],
  ["o", "frame.connectTool", { id: "beehiiv" }],
  ["o", "frame.connectTool", { id: "slack" }],
  ["v", "frame.connectTool", { id: "lads" }],
  // The team review's cards: ad drafts, their launch, the rep's emails.
  work("w.air1"), work("w.air2"), work("w.air3"), work("w.air4"), work("w.air5"),
  work("launch:air-awareness-a1"), work("launch:air-cluster-ops", "secondary"), work("w.launch0"),
  work("w.mail1"), work("w.mail2"), work("w.mail3"),
  // Who bids on your name (no company name yet).
  ["o", "frame.runSchedule", { id: "s.brand" }, "wait"],
  // Its own ABM from here.
  ["o", "/api/abm/flow", { doc: ownDoc, version: 0 }, undefined, "PUT"],
  ["o", "abm.findBuyingGroup", {}],
  ["o", "table.save", { table: "abm.list.group", rows: [] }],
  ["o", "table.save", { table: "outbound.list.old", rows: [] }],
  work("w.own1"), work("w.own2"), work("w.own3"), work("w.own4"), work("w.own5"), work("w.own6"), work("w.own7"),
];
export const tables = {
  records: `select area, kind, key, doc, case when kind = 'creatives.APPROVED' then 0 else sort end as sort from wh.records where company_id = '$C' and kind not like 'frame.%' or (company_id = '$C' and kind = 'frame.CONNECTIONS') order by kind, key`,
  needs: `select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, action, alt_action, done_at is not null as done from needs_attention where company_id = '$C' order by id`,
  jobs: `select kind, why, input, state, progress, note, error, provider, cost_usd::float as cost, attempts, created_by::text from jobs where company_id = '$C' order by kind, input::text, created_at`,
  schedules: `select id, enabled, last_status, last_job is not null as ran from agent_schedules where company_id = '$C' order by id`,
  abm: `select version, doc->'asks' as asks from abm_flow where company_id::text = '$C'`,
  state: `select key, doc from company_state where company_id = '$C' order by key`,
};
