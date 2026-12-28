// Fault regressions for problems whose fix isn't merged yet (open or partly): each test is
// the real check of the fixed behaviour, marked test.fixme until the fix lands (fix/codex3); then
// switch it on. Same stack as faults.spec.ts: the built server, the desktop app's AI bridge, the fake Claude Code.
import { execFileSync } from "node:child_process";
import { readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { test } from "@playwright/test";
import { Stack } from "./stack.mjs";
import { expect, openApp, send, skipFirstRun, type App } from "./helpers";

let app: App;
test.beforeAll(async () => {
  app = await new Stack().start();
  await skipFirstRun(app);
  await fetch(`${app.aiBase}/__script`, { method: "POST", body: JSON.stringify({ answers: [
    { match: "long essay", text: Array.from({ length: 80 }, (_, i) => `Sentence ${i + 1} of the essay.`).join(" ") },
    { match: "briefing before the crash", tools: [{ name: "run_schedule", args: { name: "Morning briefing" } }],
      text: `APPROVE-CRASH-ANSWER: it needs your yes. ${Array.from({ length: 60 }, (_, i) => `word${i}`).join(" ")}` },
    { match: "envelope question", text: "{\"answer\": \"ENVELOPE-ANSWER: the plan is to start with the ten accounts that" },
  ], default: "Fake answer {n}." }) });
});
test.afterAll(async () => { await app?.stop(); });

type Call = { ask?: string; prompt?: string; mode?: string; resumed?: boolean; session?: string; error?: string; tools?: unknown[] };
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** Kills this stack's running fake Claude Code / Codex runs (a crash takes them down with the app). */
function killCliRuns() {
  execFileSync("/bin/sh", ["-c", `for p in $(pgrep -f 'fake-ai.mjs'); do ps -E -ww -o command= -p "$p" 2>/dev/null | grep -q "FAKE_AI_HOME=$1" && ps -ww -o command= -p "$p" | grep -qv ' serve ' && kill -9 "$p"; done; true`, "sh", app.fakeHome]);
}
async function ask(text: string, chat: string, extra: Record<string, unknown> = {}) {
  const r = await app.action("chief.ask", { agent: "chief", ask: text, via: "server", chatId: chat, history: [], clientKey: crypto.randomUUID(), ...extra });
  return (r.body.id ?? r.body.result?.id) as string;
}
async function rowOf(id: string, chat: string) {
  const rows = (await app.view("chief.asks", { chatId: chat })).body.rows ?? [];
  return rows.find((x: { id: string }) => x.id === id);
}
async function settled(id: string, chat: string, ms = 150_000) {
  const t = Date.now();
  for (;;) {
    const r = await rowOf(id, chat).catch(() => undefined);
    if (r && (r.state === "done" || r.state === "failed")) return r;
    if (Date.now() - t > ms) throw new Error(`ask ${id} still ${r?.state} after ${ms} ms`);
    await sleep(400);
  }
}

// Continue after Stop forgot the conversation when the Claude Code session was gone: the fresh run got only
// "Carry on from where you stopped" (chat_mcp.rs:382), so the AI had nothing to carry on from.
test("Continue after Stop, with the CLI session gone, gives the new run the question and the partial answer", async () => {
  test.setTimeout(240_000);
  await app.fault("slow", 1, 15_000, "Write me a long essay about contract review");
  const chat = crypto.randomUUID();
  const id = await ask("Write me a long essay about contract review", chat);
  let partial = "";
  for (let i = 0; i < 60 && partial.length < 40; i++) { await sleep(250); partial = (await rowOf(id, chat))?.text ?? ""; }
  expect((await app.action("chief.stopAsk", { id })).status).toBe(200);
  const stopped = await settled(id, chat, 60_000);
  const kept = String(stopped.text ?? "");
  expect(kept.length, "the partial answer is kept").toBeGreaterThan(10);
  // The CLI session is gone (cleared, another computer, Claude Code reinstalled).
  const sessions = join(app.fakeHome, "sessions");
  for (const f of readdirSync(sessions)) rmSync(join(sessions, f), { force: true });
  const before = (await app.aiCalls()).length;
  const next = await ask("Continue", chat, { continueFrom: id });
  await settled(next, chat);
  const runs: Call[] = (await app.aiCalls()).slice(before).filter((c: Call) => !c.error);
  expect(runs.length, "a run answered the Continue").toBeGreaterThan(0);
  const input = runs.map((c) => `${c.prompt ?? ""}`).join("\n");
  expect(input, "the new run's input holds the question").toMatch(/long essay about contract review/i);
  expect(input, "and the part already written").toContain(kept.replace(/\s+/g, " ").trim().slice(0, 30));
});

// a failed send cleared the box and left "Thinking" for ever. Fixed with Retry in the Chief, media, ABM and
// Outbound chats; the team chat keeps the words in the box with Send again.
test("a refused send keeps the exact words with Retry, in the Chief, LinkedIn, ABM and a team chat", async ({ page }) => {
  test.setTimeout(240_000);
  const team = await app.action("frame.createTeamChat", { name: "team", goal: "", people: [], agents: ["chief"] });
  await openApp(page, app);
  await page.route(/\/api\/a\/(chief\.ask|frame\.postInChat|frame\.askInChat)(\?|$)/, (r) => r.fulfill({ status: 500, json: { error: "The server refused it" } }));
  const lost: string[] = [];
  for (const [name, path] of [["Chief", "/agent"], ["LinkedIn", "/agent/linkedin"], ["ABM", "/agent/abm"], ["team chat", `/agent/chat/${team.body.id}`]]) {
    await page.goto(app.base + path);
    const words = `refused in ${name} ${Math.random().toString(36).slice(2, 7)}`;
    await send(page, words);
    await page.waitForTimeout(3_000);
    const inBox = (await page.locator("#agent-composer-input").inputValue().catch(() => "")) === words;
    const retry = (await page.getByRole("button", { name: /Retry|Try again/i }).count()) > 0;
    const shown = (await page.getByText(words, { exact: true }).count()) > 0;
    if (!(retry && (inBox || shown)) && !inBox) lost.push(`${name}: box ${inBox ? "kept" : "cleared"}, Retry ${retry ? "shown" : "missing"}, words ${shown ? "shown" : "gone"}`);
  }
  expect(lost, "chats where a refused send lost the words or offered no Retry").toEqual([]);
});

// an Approve card the AI announced vanished when the app stopped before the answer ended: the proposal was held
// in memory (chat_mcp.rs:33) and only written with the finished answer.
test("an Approve card announced mid-answer is still there after the app is killed and restarted", async () => {
  test.setTimeout(300_000);
  await app.fault("slow", 1, 20_000, "Run the briefing before the crash");   // the tool call goes through, then the answer streams for 20 s
  const chat = crypto.randomUUID();
  const before = (await app.aiCalls()).length;
  const id = await ask("Run the briefing before the crash", chat);
  // The CLI run has started (it took the slow fault), made its tool call (that comes first) and is writing the rest.
  let started = false;
  for (let i = 0; i < 240 && !started; i++) { await sleep(250); started = (await (await fetch(`${app.aiBase}/__fault`)).json()).times === 0; }
  expect(started, "the CLI run started before the crash").toBe(true);
  await sleep(4_000);
  expect((await rowOf(id, chat))?.state, "the answer hadn't ended").not.toBe("done");
  killCliRuns();
  await app.restart({ crash: true });
  const row = await settled(id, chat, 200_000);
  expect(row.approve?.title ?? JSON.stringify(row).slice(0, 300), "the Approve card after the restart").toMatch(/Morning briefing/);
  // The card is the first run's, not one made again by a retry that called the tool a second time. (The fake CLI logs
  // a run when it ends, so the killed first run isn't in the log; any run that is, and called a tool, was a retry.)
  const runs = (await app.aiCalls()).slice(before).filter((c: Call) => /briefing before the crash/i.test(c.ask ?? ""));
  expect(runs.filter((c: Call) => (c.tools ?? []).length > 0).length, "retries that called the tool again").toBe(0);
});

// everyday answers off the CLI (the fallback and team chats) are capped at 900 tokens at low effort, and a cut
// JSON reply was shown raw: the person saw {"answer": "… on screen.
test("a team-chat answer cut mid-envelope shows clean words, never the JSON", async () => {
  test.fixme(true, "partly: fallback and team chats still show a cut {\"answer\": envelope raw (chat_tools.rs json_in)");
  test.setTimeout(240_000);
  const me = (await app.view("frame.session")).body.summary?.me?.id ?? "";
  const team = await app.action("frame.createTeamChat", { name: "team", goal: "", people: me ? [me] : [], agents: ["chief"] });
  const chatId = team.body.id as string;
  const at = new Date().toISOString();
  await app.action("frame.postInChat", { chatId, msgs: [{ id: "q1", from: me, at, text: "@Chief the envelope question" }, { id: "a1", from: "chief", at, thinking: true }] });
  await app.action("frame.askInChat", { chatId, msgId: "a1", agent: "chief", ask: "the envelope question" });
  let text = "";
  for (let i = 0; i < 300; i++) {
    const c = ((await app.view("frame.teamChats")).body.rows ?? []).find((x: { id: string }) => x.id === chatId);
    const m = c?.msgs?.find((x: { id: string }) => x.id === "a1");
    if (m && !m.thinking) { text = m.text ?? ""; break; }
    await sleep(500);
  }
  expect(text, "the answer arrived").toMatch(/ENVELOPE-ANSWER/);
  expect(text, "no JSON envelope on screen").not.toMatch(/\{\s*"answer"|^\s*\{|"\s*$/);
});

// when the database process dies (disk full, antivirus), nothing notices and every screen says "Something went
// wrong". It must be restarted once, or say so plainly with a way to restart. Runs last: it stops the database.
test("the database dying is noticed: restarted, or 'The database stopped' with Restart", async ({ page }) => {
  test.fixme(true, "open: nothing watches the database process (pg.rs exited() is test-only)");
  test.setTimeout(180_000);
  await openApp(page, app);
  await expect(page.locator("#agent-composer-input")).toBeVisible({ timeout: 30_000 });
  execFileSync(join(app.pg, "pg_ctl"), ["-D", join(app.dir, "data"), "-m", "immediate", "-t", "10", "stop"], { stdio: "ignore" });
  try {
    await page.waitForTimeout(5_000);
    await page.reload();
    const back = async () => (await app.view("frame.session")).status === 200;
    const said = page.getByText(/The database (stopped|isn.t running|has stopped)/i).first();
    await expect.poll(async () => (await back().catch(() => false)) || (await said.isVisible().catch(() => false)), { timeout: 60_000, message: "restarted, or said the database stopped" }).toBe(true);
    if (!(await back().catch(() => false))) await expect(page.getByRole("button", { name: /Restart/ })).toBeVisible();
    await expect(page.getByText(/Something went wrong/)).toHaveCount(0);
  } finally {
    // Back on for anything after this (the stack's own Postgres, started the way stack.mjs starts it).
    try { const port = new URL(app.dbUrl).port;
      execFileSync(join(app.pg, "pg_ctl"), ["-D", join(app.dir, "data"), "-o", `-p ${port} -k ${app.dir} -c listen_addresses=127.0.0.1`, "-w", "-l", join(app.dir, "pg.log"), "start"], { stdio: "ignore" }); } catch { /* already running */ }
  }
});
