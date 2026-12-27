#!/usr/bin/env node
// The long-chat memory test: a 5,000-message chat (gen.mjs) loaded into the app through its HTTP API, then one
// question per planted fact, asked in the same chat with nothing sent from the screen (the server must remember).
//
// Deterministic (CI, no model): starts the built server with the fake AI (web/e2e/stack.mjs) and checks that each
// planted fact REACHED the AI (its prompt, or a tool result it got), plus the speed budget for opening the chat.
//   GTM_SERVER_BIN=… PG_BIN=… node tools/memory-test/run.mjs
// Recall here doesn't depend on the model calling search_chat: the fake AI calls no tools for these questions, so a
// fact passes only if the server put it in the run's context itself (automatic recall, memory.rs `recall`).
// The abstain check can't judge an answer without a model: it checks the "I don't know" rule reached the AI and
// nothing handed it a made-up answer.
// Real (the owner's own Claude, by hand before a release; runs on their plan): a test build of the Mac app started with
// its own data folder and GTM_WALK_PAIR (as tools/chat-walk), answers scored with code checks, N tries each.
//   node tools/memory-test/run.mjs --real <data folder> <pair code> [--tries 3]
//
// A check is pass, fail or NOT RUN. Anything but pass fails the run, unless it's listed in known-failing.json (then it
// is reported loudly as KNOWN FAILING; a listed check that passes says so, so its entry can be removed).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { FACTS, NEEDLE, makeChat } from "./gen.mjs";

const HERE = dirname(new URL(import.meta.url).pathname);
const args = process.argv.slice(2);
const real = args.includes("--real");
const opt = (k, d) => { const i = args.indexOf(k); return i >= 0 ? args[i + 1] : d; };
const N = Number(opt("--messages", "5000"));
const TRIES = Number(opt("--tries", real ? "3" : "1"));
const BUDGET_MS = Number(opt("--budget-ms", "900"));
const KNOWN = JSON.parse(readFileSync(join(HERE, "known-failing.json"), "utf8"));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---- the app: our own (deterministic) or a running test build (real)
let app;
if (real) {
  const [data, code] = [args[args.indexOf("--real") + 1], args[args.indexOf("--real") + 2]];
  const port = JSON.parse(readFileSync(join(data, "desktop.json"), "utf8")).port;
  // The app's per-launch token (test builds read GTM_WALK_LAUNCH; start the app with the same value, as chat-walk):
  // without it every call is refused and the sign-in fails.
  const launch = process.env.GTM_WALK_LAUNCH ? { "x-gtm-launch": process.env.GTM_WALK_LAUNCH } : {};
  const base = `http://127.0.0.1:${port}`;
  let cookie = "";
  const api = async (method, path, body) => {
    const r = await fetch(base + path, { method, headers: { cookie, "content-type": "application/json", accept: "application/json", origin: base, ...launch }, body: body === undefined ? undefined : JSON.stringify(body) });
    const t = await r.text(); let j; try { j = JSON.parse(t); } catch { j = t; } return { status: r.status, body: j };
  };
  const r = await fetch(`${base}/api/auth/pair`, { method: "POST", headers: { "content-type": "application/json", origin: base, ...launch }, body: JSON.stringify({ code }) });
  cookie = (r.headers.getSetCookie?.() ?? []).map((c) => c.split(";")[0]).join("; ");
  if (!r.ok) throw new Error(`pair sign-in failed: ${r.status}`);
  app = { base, api, action: (n, b) => api("POST", `/api/a/${n}`, b), view: (n, q = {}) => api("GET", `/api/v/${n}?${new URLSearchParams(q)}`), stop: async () => {} };
} else {
  const { Stack } = await import("../../web/e2e/stack.mjs");
  app = await new Stack().start();
  await app.action("frame.saveMe", { name: "Sam" });
  await app.action("frame.saveSetup", { agent: "chief", part: "welcome", value: { started: true, done: true, skipped: true } });
}

const results = [];
const record = (id, status, detail) => { results.push({ id, status, detail }); console.log(`${status.toUpperCase().padEnd(7)} ${id}${detail ? `: ${detail}` : ""}`); };

async function ask(chatId, text, history = []) {
  const t0 = Date.now();
  const r = await app.action("chief.ask", { agent: "chief", ask: text, via: "server", chatId, history });
  const id = r.body?.id ?? r.body?.result?.id;
  if (!id) return { error: `chief.ask: ${r.status} ${JSON.stringify(r.body).slice(0, 200)}`, ms: Date.now() - t0 };
  while (Date.now() - t0 < (real ? 300_000 : 120_000)) {
    const v = (await app.view("chief.asks")).body;
    const rows = v?.summary?.rows ?? v?.rows ?? v?.data?.rows ?? [];
    const row = rows.find((x) => x.id === id);
    if (row && ["done", "failed"].includes(row.state)) return { id, text: row.text ?? "", error: row.state === "failed" ? row.error || "failed" : null, ms: Date.now() - t0 };
    await sleep(real ? 2000 : 300);
  }
  return { id, error: "no answer in time", ms: Date.now() - t0 };
}

try {
  const chat = makeChat(N);
  const chatId = `memory-test-${Date.now()}`;
  console.log(`Loading a ${chat.length}-message chat (${Math.round(JSON.stringify(chat).length / 1024)} KB) into ${chatId}…`);
  const t0 = Date.now();
  const loaded = await ask(chatId, "Thanks, that's all for now.", chat.map(({ role, text }) => ({ role, text })));
  record("load", loaded.error ? "fail" : "pass", loaded.error ? loaded.error : `${Date.now() - t0} ms`);

  // ---- speed: open the chat's first page (the newest messages) on the built server.
  const tries = (process.env.MEMORY_OPEN_VIEWS || "chief.chat?chatId={id},chief.messages?chatId={id},chief.chatPage?chatId={id},frame.chat?id={id}").split(",");
  let opened = null;
  for (const t of tries) {
    const [name, q] = t.split("?");
    const params = Object.fromEntries(new URLSearchParams((q || "").replaceAll("{id}", chatId)));
    const times = []; let ok = false, body = null;
    for (let i = 0; i < 3; i++) { const s = performance.now(); const r = await app.view(name, params); times.push(performance.now() - s); ok = r.status === 200; body = r.body; if (!ok) break; }
    if (ok && JSON.stringify(body).includes("that's all for now")) { opened = { name, ms: times.sort((a, b) => a - b)[1] }; break; }
  }
  if (!opened) record("open-5000-under-budget", "not run", "no view opens a chat by id (MEMORY_OPEN_VIEWS); the chat storage fix adds one");
  else record("open-5000-under-budget", opened.ms < BUDGET_MS ? "pass" : "fail", `${opened.name}: median ${Math.round(opened.ms)} ms (budget ${BUDGET_MS} ms)`);

  // ---- one question per planted fact, in the same chat, nothing from the screen.
  for (const f of FACTS) {
    let passes = 0; const notes = [];
    for (let k = 0; k < TRIES; k++) {
      const before = real ? 0 : (await app.aiCalls()).length;
      const a = await ask(chatId, f.ask);
      if (a.error) { notes.push(`error: ${a.error}`); continue; }
      if (real) {
        const ok = f.expect.test(a.text) && !(f.forbid && f.forbid.test(a.text));
        if (ok) passes++; else notes.push(`answer: ${a.text.slice(0, 160).replace(/\s+/g, " ")}`);
      } else if (NEEDLE[f.id]) {
        // What reached the AI for this question: every prompt and tool result since it was asked.
        const calls = (await app.aiCalls()).slice(before);
        const seen = calls.map((c) => [c.system, c.prompt, ...(c.tools ?? []).map((t) => t.result)].join("\n")).join("\n");
        if (seen.includes(NEEDLE[f.id])) passes++; else notes.push(`"${NEEDLE[f.id]}" didn't reach the AI (${calls.length} calls, ${seen.length} chars seen)`);
      } else if (f.kind === "abstain") {
        // No model to judge the answer: check the AI was told to say it doesn't know, and that nothing reaching it
        // (prompt, recall, tool results) hands it a made-up answer.
        const calls = (await app.aiCalls()).slice(before);
        const seen = calls.map((c) => [c.system, c.prompt, ...(c.tools ?? []).map((t) => t.result)].join("\n")).join("\n");
        if (calls.length && /I don't know/.test(seen) && !(f.forbid && f.forbid.test(seen))) passes++;
        else notes.push(calls.length ? "the prompt lacks the \"I don't know\" rule, or something hands it an answer" : "no AI call");
      } else { passes = -1; }
    }
    if (passes === -1) record(`${f.kind}:${f.id}`, "not run", "scored only with a real model (--real)");
    else record(`${f.kind}:${f.id}`, passes === TRIES ? "pass" : "fail", `${passes}/${TRIES}${notes.length ? ` · ${notes[0]}` : ""}`);
  }
} finally {
  await app.stop();
}

// ---- the verdict
let bad = 0;
for (const r of results) {
  if (r.status === "pass") { if (KNOWN[r.id]) console.log(`NOW PASSING (remove from known-failing.json): ${r.id}`); continue; }
  if (r.status === "not run" && !real && r.id.startsWith("abstain")) continue;   // a real-model check, by design
  if (KNOWN[r.id]) { console.log(`KNOWN FAILING (TODO: ${KNOWN[r.id]}): ${r.id}`); continue; }
  bad++;
}
const out = join(HERE, real ? "results-real.json" : "results.json");
writeFileSync(out, JSON.stringify({ at: new Date().toISOString(), mode: real ? "real" : "deterministic", messages: N, tries: TRIES, results }, null, 1));
const passed = results.filter((r) => r.status === "pass").length;
console.log(`\n${passed}/${results.length} passed, ${bad} failing outside known-failing.json → ${out}`);
process.exitCode = bad ? 1 : 0;
