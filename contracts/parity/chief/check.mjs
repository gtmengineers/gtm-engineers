// The Chief's jobs and chief.delegate (part 3b-2a): briefs, weekly review, team review, asks, team-chat
// answers, a failing schedule, and asks routed to other agents' actions.
export const people = { e: "editor3b@example.com", v: "viewer3b@example.com" };
export const kinds = ["chief.%"];
export const rustTasks = ["b_run"];
export async function mask(id, sql) {
  const b = await sql(`select id, paused from spend_budgets where company_id = $1 order by paused`, [id]);
  return { bud: b.find((x) => !x.paused)?.id, bp: b.find((x) => x.paused)?.id };
}
export async function before(_c, sql) {
  await sql(`update users set name = 'Ówen Owner' where email = 'owner@example.com'; update users set name = 'Eddie Editor' where email = 'editor3b@example.com'`);
}
export const presses = () => [
  ["o", "chief.delegate", { ask: "add acme2.com and beta.io as competitors" }],
  ["o", "chief.delegate", { ask: "what competitors am I watching?" }],
  ["o", "chief.delegate", { ask: "how can I add keywords?" }],
  ["o", "chief.delegate", { ask: "remove beta.io from competitors" }],
  ["o", "chief.delegate", { agent: "search", ask: "hello there" }],
  ["v", "chief.delegate", { ask: "add z.io as a competitor" }],
  ["e", "chief.delegate", { ask: "add acme2.com as a competitor" }],
  ["e", "chief.delegate", { ask: "what keywords am I tracking?" }],
  ["o", "chief.delegate", { ask: "what prompts are we checking" }],
  ["o", "chief.delegate", { ask: "add the prompt" }],
  ["o", "frame.runSchedule", { id: "c.brief" }, "wait"],
  ["o", "frame.runSchedule", { id: "c.team" }, "wait"],
  ["o", "frame.runSchedule", { id: "c.team" }, "wait"],
  ["o", "frame.runSchedule", { id: "c.weekly" }, "wait"],
  ["o", "frame.runSchedule", { id: "c.fail" }, "wait"],
  ["e", "chief.ask", { ask: "what competitors am I watching?" }, "wait"],
  ["o", "chief.ask", { agent: "search", ask: "hello, how are things", model: "claude-haiku-5-5" }, "wait"],
  ["o", "chief.ask", { ask: "how can I add competitors?" }, "wait"],
  ["o", "chief.ask", { ask: "add gamma.io as a competitor" }, "wait"],
  ["o", "frame.askInChat", { chatId: "launch", msgId: "t1", agent: "search", ask: "add beta2.io as a competitor" }, "wait"],
  ["e", "frame.askInChat", { chatId: "launch", msgId: "t2", agent: "search", ask: "how is it going" }, "wait"],
  ["o", "frame.runSchedule", { id: "c.brief" }, "wait"],
];
const day = (s) => `to_char(${s}, 'YYYY-MM-DD')`;
export const tables = {
  records: `select area, kind, regexp_replace(doc::text, 'tr-(a[0-9])-[0-9]+', 'tr-\\1-<t>', 'g') as doc, regexp_replace(key, 'tr-(a[0-9])-[0-9]+', 'tr-\\1-<t>') as k2, sort from wh.records where company_id = '$C' and (kind like 'abm.%' or kind = 'frame.COMPETITORS') order by kind, key`,
  state: `select key, doc from company_state where company_id = '$C' order by key`,
  schedules: `select id, enabled, last_status, last_job is not null as ran, last_at is not null as at from agent_schedules where company_id = '$C' order by id`,
  needs: `select id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, action, alt_action, done_at is not null as done from needs_attention where company_id = '$C' order by id`,
  jobs: `select kind, why, schedule_id, input, state, progress, note, error, provider, cost_usd::float as cost, attempts, created_by::text from jobs where company_id = '$C' and created_at > now() - interval '1 hour' order by created_at, kind, input::text`,
  msgs: `select chat_id, id, author, text, event, thinking from chat_messages where company_id = '$C' order by chat_id, id`,
  brief: `select ${day("day")} as day, quiet, text, items, source from wh_mart.daily_brief where company_id = '$C'`,
  weekly: `select ${day("week")} as week, headline, text, numbers, moves, source from wh_mart.weekly_review where company_id = '$C'`,
  reviews: `select changed, moves, ai, queries, note, since = 'epoch' as first from team_reviews where company_id = '$C' order by at`,
};
