// Playbooks, goal playbooks and the influencer finder (3b-2b): the Chief's playbook actions, the views
// chief.playbooks and chief.finder, the price form's answer, and every playbook.* and goal.* job run to the end.
// This folder's companies have their own ABM (abm_flow); playbooks-wh runs the same presses on companies that only
// have the older warehouse ABM records.
export const people = { e: "editorpb@example.com", v: "viewerpb@example.com" };
export const kinds = ["playbook.%", "goal.%"];
export const rustTasks = ["b_run"];
export async function mask(id, sql) {
  const m = await sql(`select id from spend_budgets where company_id = $1 and not catch_all`, [id]);
  return { bud: m[0]?.id };
}
const V = (id, q = "") => ["o", `/api/v/${id}${q}`, undefined, false, "GET"];
const TOK = (c, x) => `${c.act === "Act A" ? "pl_AAAAAAAAAAAAAAAAAAAAA" : "pl_BBBBBBBBBBBBBBBBBBBBB"}${x}`;
const NEW_PB = "Watch https://www.linkedin.com/in/jane-doe/ for who likes and comments\nJudge ICP fit and set the tier\nTell the team what the run found";
export const presses = (c) => [
  V("chief.playbooks"),
  V("chief.finder", "?id=pb-inf2"),
  V("chief.finder", "?id=pb-inf2&state=price"),
  V("chief.finder", "?id=nope"),
  // Writing and changing playbooks
  ["v", "chief.draftPlaybook", { text: NEW_PB }],
  ["x", "chief.draftPlaybook", { text: NEW_PB }],
  ["o", "chief.draftPlaybook", { text: "too short" }],
  ["o", "chief.draftPlaybook", { id: "nope", change: "x" }],
  ["o", "chief.draftPlaybook", { id: "pb-li", change: "Find each person's company" }],
  ["e", "chief.draftPlaybook", { text: NEW_PB }],
  ["o", "chief.draftPlaybook", { text: "Get 20 webinar signups by 2027-05-01\nBudget: $500", picked: { steps: [{ id: "pr.podcasts", why: "Guests bring signups" }, { id: "nope.play" }], missing: [{ part: "Run the webinar", why: "Nobody hosts it" }] } }],
  ["o", "chief.draftPlaybook", { text: "Get 20 webinar signups by 2027-05-01" }],
  ["o", "chief.draftPlaybook", { id: "pb-fol", change: "Starting point: 1500" }],
  ["o", "chief.pickPlays", { text: "Get 30 podcast guest spots by 2027-06-30" }],
  ["o", "chief.pickPlays", { text: "hello there" }],
  ["v", "chief.pickPlays", { text: "Get 30 podcast guest spots by 2027-06-30" }],
  // Switching on and off
  ["o", "chief.updatePlaybook", { id: "nope", patch: { state: "on" } }],
  ["o", "chief.updatePlaybook", { id: "pb-vis", patch: { state: "on" } }],
  ["o", "chief.updatePlaybook", { id: "pb-nosrc", patch: { state: "on" } }],
  ["o", "chief.updatePlaybook", { id: "pb-fol", patch: { state: "on" } }],
  ["o", "chief.updatePlaybook", { id: "pb-li", patch: { state: "on", name: "  Engagers  " } }],
  ["e", "chief.updatePlaybook", { id: "pb-li", patch: { name: "" } }],
  ["o", "chief.updatePlaybook", { id: "pb-inf2", patch: { name: "Launch two" } }],
  ["o", "chief.updatePlaybook", { id: "pb-off", patch: { state: "bogus" } }],
  // Tests and runs
  ["o", "chief.testPlaybook", { id: "pb-fol" }],
  ["o", "chief.testPlaybook", { id: "nope" }],
  ["o", "chief.testPlaybook", { id: "pb-li" }, "wait"],
  ["e", "chief.testPlaybook", { id: "pb-vis" }, "wait"],
  ["o", "chief.testPlaybook", { id: "pb-nosrc" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-vis" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-li" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-off" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-gone" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-vis" }, "wait"],
  // Own steps
  ["o", "chief.editSteps", { id: "pb-li", keys: ["l0-src.engagers", "l3-judge.icp", "l8-tell.team"] }],
  ["o", "chief.editSteps", { id: "pb-li", add: ["find.company", "split.internal"], words: "Post the list in Slack" }],
  ["o", "chief.editSteps", { id: "pb-li", keys: [] }],
  ["o", "chief.editSteps", { id: "nope" }],
  ["o", "chief.editSteps", { id: "pb-vis", keys: ["l0-src.visitors", "l1-judge.icp", "l2-todo.connect", "l4-abm.add", "l5-tell.team"] }],
  ["o", "chief.askForStep", { id: "pb-li", key: "l9" }],
  ["o", "chief.askForStep", { id: "pb-vis", key: "l3" }],
  ["o", "chief.askForStep", { id: "pb-vis", key: "l1-judge.icp" }],
  // Goals: plan, yes, reviews, numbers by hand
  ["o", "chief.approvePlan", { id: "pb-ads" }],
  ["o", "chief.planGoal", { id: "pb-li" }],
  ["o", "chief.planGoal", { id: "pb-ads" }, "wait"],
  ["o", "chief.planGoal", { id: "pb-fol" }, "wait"],
  ["o", "chief.planGoal", { id: "pb-folx" }, "wait"],
  ["o", "chief.planGoal", { id: "pb-cus" }, "wait"],
  ["o", "chief.approvePlan", { id: "pb-ads" }, "wait"],
  ["o", "chief.approvePlan", { id: "pb-fol" }, "wait"],
  ["o", "chief.approvePlan", { id: "pb-folx" }, "wait"],
  ["e", "chief.approvePlan", { id: "pb-cus" }, "wait"],
  ["o", "chief.approvePlan", { id: "pb-cus" }],
  ["o", "chief.logGoal", { id: "pb-fol", value: "1,350" }],
  ["o", "chief.logGoal", { id: "pb-cus", value: " 4 " }],
  ["o", "chief.logGoal", { id: "pb-cus", value: "" }],
  ["o", "chief.logGoal", { id: "pb-fol", value: "lots" }],
  ["o", "chief.logGoal", { id: "pb-fol", value: "-3" }],
  ["o", "chief.logGoal", { id: "pb-ads", value: "3" }],
  ["o", "chief.updatePlaybook", { id: "pb-ads", patch: { state: "off" } }],
  ["o", "chief.updatePlaybook", { id: "pb-ads", patch: { state: "on" } }],
  ["o", "frame.runSchedule", { id: "playbook:pb-ads" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-fol" }, "wait"],
  ["o", "frame.decideWork", { id: "w.boost", choice: "primary" }, "wait"],
  ["o", "frame.decideWork", { id: "w.move", choice: "primary" }, "wait"],
  ["o", "frame.decideWork", { id: "w.drafts", choice: "primary" }, "wait"],
  ["o", "frame.decideWork", { id: "w.drafts2", choice: "primary" }, "wait"],
  ["o", "chief.editSteps", { id: "pb-ads", keys: ["g.research.keywords", "g.make.meta", "g.review.ads"] }],
  // The influencer finder
  ["o", "chief.finderStep", { id: "pb-ads", what: "pick" }],
  ["o", "chief.finderStep", { id: "pb-inf", what: "nope" }],
  ["o", "chief.finderStep", { id: "pb-inf", what: "readPeople" }],
  ["o", "chief.finderStep", { id: "pb-inf", what: "findLaunches" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf", what: "findLaunches" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf", what: "addLaunches", links: "see https://x.com/maker/status/1234567890123 and https://twitter.com/other_one/status/99887766554433" }],
  ["o", "chief.finderStep", { id: "pb-inf", what: "addLaunches", links: "https://x.com/maker/status/1234567890123" }],
  ["o", "chief.finderStep", { id: "pb-inf", what: "removeLaunch", key: "1234567890123" }],
  ["o", "chief.finderStep", { id: "pb-inf", what: "readPeople" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf", what: "warmed", on: true }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "dmSent", key: "theomoreau_growth" }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "dmSent", key: "nobody" }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "setPrice", key: "noranguyen", price: "$1.2k for a thread" }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "setPrice", key: "noranguyen", price: "cheap" }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "setState", key: "zoebrooks", state: "no" }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "setState", key: "zoebrooks", state: "maybe" }],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "askToday" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "sendEmails" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "sendEmails" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "askToday" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf2", what: "pick" }, "wait"],
  ["o", "chief.finderStep", { id: "pb-inf", what: "pick" }, "wait"],
  ["o", "frame.runSchedule", { id: "playbook:pb-inf2" }, "wait"],
  ["v", "chief.finderStep", { id: "pb-inf2", what: "pick" }],
  // The price form (public)
  ["x", `/api/price/demo`, { price: "300" }],
  ["x", `/api/price/demo`, { price: "free" }],
  ["x", `/api/price/demo`, "not json"],
  ["x", `/api/price/pl_short`, { price: "300" }],
  ["x", `/api/price/pl_zzzzzzzzzzzzzzzzzzzzzz`, { price: "300" }],
  ["x", `/api/price/${TOK(c, "a")}`, { price: "$450", format: "thread", note: "  happy   to help  " }],
  ["x", `/api/price/${TOK(c, "a")}`, { no: true, note: "changed my mind" }],
  ["x", `/api/price/${TOK(c, "b")}`, { price: "100" }],
  ["x", `/api/price/${TOK(c, "c")}`, { price: "100" }],
  ["x", `/api/price/${TOK(c, "a")}`, null],
  // After everything
  V("chief.playbooks"),
  V("chief.finder", "?id=pb-inf2"),
  V("chief.finder", "?id=pb-inf2&state=picked"),
  ["o", "chief.deletePlaybook", { id: "pb-nosrc" }],
  ["o", "chief.deletePlaybook", { id: "pb-li" }],
  ["v", "chief.deletePlaybook", { id: "pb-vis" }],
  V("chief.playbooks"),
];
const ISO = /\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?(Z|[+-]\d\d:?\d\d)?/g;
/** Fresh times, the new playbooks' ids, links and the sample people read from each company's own id. */
export const norm = (s) => s
  .replace(ISO, "<ts>")
  .replace(/"version":\d+/g, '"version":"<v>"')
  .replace(/pb-[0-9a-z]{8}(?![\w-])/g, "pb-<new>")
  .replace(/pb-([a-z0-9-]+)-(\d+)-[0-9a-z]{8}(?![\w])/g, "pb-$1-$2-<t>")
  .replace(/:run:\d+/g, ":run:<t>")
  .replace(/th_[A-Za-z0-9_-]+/g, "th_<t>")
  .replace(/pl_[A-Za-z0-9_-]{22}/g, "pl_<t>")
  // "Everything else": every company's catch-all budget, made on first use (after the mask is taken).
  .replace(/bud_[0-9a-z]{13}(?![\w-])/g, "<cab>")
  .replace(/demo-[0-9a-z]+-(\d+)/g, "demo-<t>-$1")
  .replace(/\d[\d,]* people quoted or reposted/g, "<n> people quoted or reposted");
const T = (s) => s;
export const tables = {
  playbooks: T(`select id, name, prompt, steps, state, url, tested, last_run, goal, created_by is not null as by from playbooks where company_id = '$C' order by id`),
  needs: `select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, action, alt_action, done_at is not null as done from needs_attention where company_id = '$C' order by id`,
  records: `select area, kind, key, doc, sort from wh.records where company_id = '$C' and (kind like 'goal.%' or kind like 'abm.%' or kind like 'chief.%') and kind <> 'goal.PEOPLE.pb-inf' order by kind, key`,
  boosters: `select count(*) > 0 as some from wh.records where company_id = '$C' and kind = 'goal.PEOPLE.pb-inf'`,
  abm: `select doc, version from abm_flow where company_id = '$C'`,
  schedules: `select id, agent, name, job, input, frequency, time, enabled, price, next_at is not null as next, last_status from agent_schedules where company_id = '$C' order by id`,
  jobs: `select kind, why, input - 'userId' as input, state, progress, note, error, provider, cost_usd::float as cost, created_by is not null as by from jobs where company_id = '$C' and created_at > now() - interval '1 hour' order by created_at, kind, input::text`,
  links: `select playbook_id, person_key, answers, answered_at is not null as answered from price_links where company_id = '$C' order by playbook_id, person_key`,
  triggers: `select id, name, event, enabled from agent_triggers where company_id = '$C' order by id`,
};
