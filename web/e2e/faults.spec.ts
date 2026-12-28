// Faults a customer will hit, against the built server and the desktop app's own AI bridge running the fake Claude Code
// (each answer is one CLI run calling the app's tools over MCP, as on the Mac): the app dies mid-answer and comes back,
// a double click on Send, the network drops mid-answer, a tool did its work and then the AI died, an Approve card, Stop
// and Continue, and Codex. Each must end in one answer (or a plain "Interrupted" with Try again), never a spinner for
// ever, a doubled question or work done twice.
import { test } from "@playwright/test";
import { Stack } from "./stack.mjs";
import { expect, known, openApp, send, skipFirstRun, watch, type App } from "./helpers";

let app: App;
test.beforeAll(async () => {
  app = await new Stack().start();
  await skipFirstRun(app);
  await fetch(`${app.aiBase}/__script`, { method: "POST", body: JSON.stringify({ answers: [
    { match: "crash question", text: "CRASH-ANSWER: recovered." },
    { match: "double question", text: "DOUBLE-ANSWER: once." },
    { match: "offline question", text: "OFFLINE-ANSWER: still here." },
    { match: "keep the sundays rule", tools: [{ name: "remember", args: { text: "we never email anyone on Sundays" } }], text: "KEPT-ANSWER: noted." },
    { match: "briefing now", tools: [{ name: "run_schedule", args: { name: "Morning briefing" } }], text: "APPROVE-ANSWER: it needs your yes." },
    { match: "long essay", text: Array.from({ length: 80 }, (_, i) => `Sentence ${i + 1} of the essay.`).join(" ") },
    { match: "codex question", tools: [{ name: "connections", args: {} }], text: "CODEX-ANSWER: checked." },
  ], default: "Fake answer {n}." }) });
});
test.afterAll(async () => { await app?.stop(); });

type Call = { ask?: string; mode?: string; resumed?: boolean; session?: string; priorTurns?: number; tools?: { name: string; result: string; isError: boolean }[]; answer?: string | null };
const callsFor = async (re: RegExp): Promise<Call[]> => (await app.aiCalls()).filter((c: Call) => re.test(c.ask ?? ""));
const asksFor = async (re: RegExp) => (await callsFor(re)).length;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** An ask the way the chat sends it; then its row once it's done (or failed). */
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
    const r = await rowOf(id, chat);
    if (r && (r.state === "done" || r.state === "failed")) return r;
    if (Date.now() - t > ms) throw new Error(`ask ${id} still ${r?.state} after ${ms} ms`);
    await sleep(400);
  }
}

test("the app is killed mid-answer and restarted: the answer recovers or says Interrupted with Try again", async ({ page }) => {
  await openApp(page, app);
  await app.fault("slow", 1, 8_000, "Here is the crash question");          // the AI takes 8 s: the crash lands mid-answer
  await send(page, "Here is the crash question");
  await page.waitForTimeout(2_500);
  await app.restart({ crash: true });         // kill -9 server and worker (a crash, a force quit, a power cut)
  await page.reload();
  await known("answer-recovers-after-crash", async () => {
    const answer = page.getByText(/CRASH-ANSWER/);
    const interrupted = page.getByText(/Interrupted/i);
    await expect(answer.or(interrupted).first()).toBeVisible({ timeout: 60_000 });
    if (await interrupted.isVisible()) {
      // The retry the chat offers sends the question once more.
      await page.getByRole("button", { name: "Try again", exact: true }).last().click();
      await expect(answer).toBeVisible({ timeout: 60_000 });
    }
  });
});

// Signed out when the app last looked, signed in since (in Terminal, on their site): the very next question is answered,
// never "No AI on this computer is ready".
test("the first question after signing in to the AI is answered", async () => {
  await app.fault("signedout");
  for (const n of [1, 2]) {
    const r = await settled(await ask(`signed out question ${n}`, "c-signin"), "c-signin");
    expect(r.state, JSON.stringify(r)).toBe("failed");
  }
  await app.fault("none");
  const r = await settled(await ask("signed in again question", "c-signin"), "c-signin");
  expect(r.state, JSON.stringify(r)).toBe("done");
  expect(r.text).toMatch(/Fake answer/);
});

test("double-click on Send sends one question and gets one answer", async ({ page }) => {
  const errors = watch(page);
  await openApp(page, app);
  await send(page, "A double question for you", "double-click");
  await expect(page.getByText(/DOUBLE-ANSWER/).first()).toBeVisible({ timeout: 60_000 });
  await page.waitForTimeout(3_000);
  await known("double-send-one-answer", async () => {
    expect(await page.getByText("A double question for you", { exact: true }).count(), "question bubbles").toBe(1);
    expect(await page.getByText(/DOUBLE-ANSWER/).count(), "answers").toBe(1);
    expect(await asksFor(/double question/), "asks that reached the AI").toBe(1);
  });
  expect(errors).toEqual([]);
});

test("the network drops mid-answer: the answer still arrives when it's back", async ({ page, context }) => {
  await openApp(page, app);
  await app.fault("slow", 1, 6_000, "An offline question");
  await send(page, "An offline question");
  await page.waitForTimeout(1_500);
  await context.setOffline(true);
  await page.waitForTimeout(4_000);
  await context.setOffline(false);
  await known("answer-after-network-drop", async () => {
    await expect(page.getByText(/OFFLINE-ANSWER/)).toBeVisible({ timeout: 60_000 });
  });
});

test("answers go through the app's one-run path: the fake Claude Code, never the old step loop", async () => {
  const calls = await app.aiCalls();
  const asks = calls.filter((c: Call) => /question/.test(c.ask ?? ""));
  expect(asks.length).toBeGreaterThan(0);
  expect(asks.filter((c: Call) => c.mode !== "claude" && c.mode !== "codex"), "asks answered outside a CLI run").toEqual([]);
});

test("a tool did its work, then the AI died: the retry replays the tool's result, the work isn't done twice", async () => {
  test.setTimeout(240_000);
  const sundays = async () => ((await app.view("chief.memory")).body.rows ?? []).filter((n: { text: string }) => /Sundays/.test(n.text));
  await app.fault("cut", 1);                 // the CLI dies mid-answer, after its tool call went through
  const chat = crypto.randomUUID();
  const id = await ask("Please keep the Sundays rule", chat);
  // The note is kept by the first run; the person drops it while the answer waits to be tried again (30–60 s).
  let kept: { id: string }[] = [];
  for (let i = 0; i < 80 && !kept.length; i++) { await sleep(250); kept = await sundays(); }
  expect(kept.length, "the first run's tool kept the note").toBe(1);
  await app.action("chief.memoryForget", { id: kept[0]!.id });
  const row = await settled(id, chat);
  expect(row.text).toMatch(/KEPT-ANSWER/);
  const runs = (await callsFor(/keep the sundays rule/i)).filter((c) => c.tools?.length);
  expect(runs.length, "the retry ran the tool call again").toBeGreaterThanOrEqual(1);
  expect(runs.every((r) => !r.tools![0]!.isError), JSON.stringify(runs.map((r) => r.tools))).toBe(true);
  expect(await sundays(), "the retry got the saved result: the note wasn't kept a second time").toEqual([]);
});

test("an asks-first tool shows one Approve card; approving runs it once", async () => {
  test.setTimeout(180_000);
  const chat = crypto.randomUUID();
  const id = await ask("Run the briefing now", chat);
  const row = await settled(id, chat);
  expect(row.text).toMatch(/APPROVE-ANSWER/);
  expect(row.approve?.title ?? JSON.stringify(row)).toMatch(/Morning briefing/);
  const yes = await app.action("chief.runCall", { callId: id });
  expect(yes.status, JSON.stringify(yes.body)).toBe(200);
  const again = await app.action("chief.runCall", { callId: id });
  expect(again.status, "a second yes is refused").toBe(400);
  expect(JSON.stringify(again.body)).toMatch(/Already decided/);
});

test("Stop keeps what was written; Continue carries on in the same session", async () => {
  test.setTimeout(240_000);
  await app.fault("slow", 1, 15_000, "Write me a long essay");        // the answer takes 15 s to stream: Stop lands in the middle
  const chat = crypto.randomUUID();
  const id = await ask("Write me a long essay", chat);
  let partial = "";
  for (let i = 0; i < 60 && partial.length < 40; i++) { await sleep(250); partial = (await rowOf(id, chat))?.text ?? ""; }
  const stop = await app.action("chief.stopAsk", { id });
  expect(stop.status, JSON.stringify(stop.body)).toBe(200);
  const row = await settled(id, chat, 60_000);
  expect(row.state).toBe("done");
  expect((row.text ?? "").length, "the partial answer is kept").toBeGreaterThan(10);
  expect(row.text).not.toMatch(/Sentence 80 of the essay/);
  const next = await ask("Continue", chat, { continueFrom: id });
  const done = await settled(next, chat);
  expect(done.state).toBe("done");
  const [cont] = await callsFor(/Carry on from where you stopped/);
  expect(cont?.resumed, "Continue resumed the stopped run's session").toBe(true);
  expect(cont?.priorTurns, "with the stopped turn in it").toBeGreaterThanOrEqual(1);
});

test("Codex: one answer with a tool call, then a second message resumes its session", async () => {
  test.setTimeout(180_000);
  app.setAi("codex:");
  try {
    const chat = crypto.randomUUID();
    const id = await ask("A codex question", chat);
    const row = await settled(id, chat);
    expect(row.text).toMatch(/CODEX-ANSWER/);
    const [c] = await callsFor(/codex question/);
    expect(c?.mode).toBe("codex");
    expect(c?.tools?.[0]?.isError, JSON.stringify(c?.tools)).toBe(false);
    const id2 = await ask("Another codex question", chat);
    await settled(id2, chat);
    const [c2] = await callsFor(/another codex question/i);
    expect(c2?.resumed, "the second message resumed the Codex session").toBe(true);
    expect(c2?.session).toBe(c?.session);
  } finally {
    app.setAi("auto");
  }
});
