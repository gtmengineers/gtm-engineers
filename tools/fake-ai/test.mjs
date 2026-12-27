// Checks of the fake AI itself: node --test tools/fake-ai/test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { claudeArgProblems, codexArgProblems, schemaProblems } from "./fake-ai.mjs";

const HERE = dirname(new URL(import.meta.url).pathname);
const FAKE = join(HERE, "fake-ai.mjs");

function setup() {
  const root = mkdtempSync(join(tmpdir(), "fake-ai-test-"));
  const bin = join(root, "bin"), home = join(root, "state");
  execFileSync(process.execPath, [FAKE, "install", bin, "--home", home]);
  return { root, bin, home, calls: () => readFileSync(join(home, "calls.jsonl"), "utf8").trim().split("\n").map((l) => JSON.parse(l)) };
}
const fault = (s, name, times = 1) => execFileSync(process.execPath, [FAKE, "fault", name, "--times", String(times), "--home", s.home]);
// What the Mac app passes today (desktop/src-tauri/src/ai.rs ask_claude), plus the MCP way decided on 24 Dec.
const SAFE = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--tools", "", "--strict-mcp-config", "--setting-sources=", "--no-session-persistence", "--model", "sonnet"];
const line = (text) => JSON.stringify({ type: "user", message: { role: "user", content: [{ type: "text", text }] } }) + "\n";
const run = (s, args, input = "", cli = "claude") => spawnSync(join(s.bin, cli), args, { input, encoding: "utf8", timeout: 20_000 });
const events = (stdout) => stdout.trim().split("\n").map((l) => { try { return JSON.parse(l); } catch { return { bad: l }; } });

test("answers in Claude Code's stream-json shape", () => {
  const s = setup();
  const r = run(s, SAFE, line("The person says: hello there"));
  assert.equal(r.status, 0, r.stderr);
  const e = events(r.stdout);
  assert.equal(e[0].type, "system"); assert.equal(e[0].subtype, "init"); assert.ok(e[0].session_id);
  const res = e.find((x) => x.type === "result");
  assert.equal(res.is_error, false); assert.match(res.result, /Hello! I'm the fake AI/);
  assert.equal(s.calls()[0].ask, "hello there");
});

test("version and sign-in like the real CLIs", () => {
  const s = setup();
  assert.match(run(s, ["--version"]).stdout, /Claude Code/);
  assert.equal(JSON.parse(run(s, ["auth", "status", "--json"]).stdout).loggedIn, true);
  fault(s, "signedout", 5);
  assert.equal(JSON.parse(run(s, ["auth", "status", "--json"]).stdout).loggedIn, false);
  assert.match(run(s, ["login", "status"], "", "codex").stdout, /Not logged in/);
});

test("each fault behaves as described", () => {
  const s = setup();
  const res = (r) => events(r.stdout).find((x) => x.type === "result");
  fault(s, "limit"); let r = run(s, SAFE, line("hi")); assert.equal(r.status, 1); assert.equal(res(r).is_error, true); assert.match(res(r).result, /usage limit/);
  fault(s, "signedout"); r = run(s, SAFE, line("hi")); assert.equal(r.status, 1); assert.match(res(r).result, /login/);
  fault(s, "error_success"); r = run(s, SAFE, line("hi")); assert.equal(r.status, 0); assert.equal(res(r).subtype, "success"); assert.equal(res(r).is_error, true);
  fault(s, "exit"); r = run(s, SAFE, line("hi")); assert.equal(r.status, 1); assert.equal(res(r), undefined);
  fault(s, "malformed"); r = run(s, SAFE, line("hi")); assert.equal(r.status, 0); assert.ok(events(r.stdout).some((x) => x.bad));
  fault(s, "cut"); r = run(s, [...SAFE, "--include-partial-messages"], line("tell me a long story about many things please")); assert.equal(r.signal, "SIGKILL"); assert.equal(res(r), undefined);
  assert.ok(events(r.stdout).some((x) => x.type === "stream_event"));
  fault(s, "retry"); r = run(s, SAFE, line("hi")); assert.ok(events(r.stdout).some((x) => x.subtype === "api_retry")); assert.equal(res(r).is_error, false);
  const t = Date.now(); execFileSync(process.execPath, [FAKE, "fault", "slow", "--times", "1", "--delay", "1500", "--home", s.home]);
  r = run(s, SAFE, line("a few words here")); assert.ok(Date.now() - t >= 1400); assert.equal(res(r).is_error, false);
  fault(s, "silent"); r = spawnSync(join(s.bin, "claude"), SAFE, { input: line("hi"), encoding: "utf8", timeout: 1500 }); assert.equal(r.signal, "SIGTERM");
  // Faults are used up: the next call is fine.
  r = run(s, SAFE, line("hi")); assert.equal(r.status, 0);
});

test("--resume continues a session; an unknown one is refused", () => {
  const s = setup();
  writeFileSync(join(s.home, "script.json"), JSON.stringify({ answers: [], default: "turn {turn}" }));
  const first = events(run(s, SAFE, line("one")).stdout).find((x) => x.type === "result");
  assert.equal(first.result, "turn 1");
  const again = events(run(s, [...SAFE, "--resume", first.session_id], line("two")).stdout).find((x) => x.type === "result");
  assert.equal(again.result, "turn 2"); assert.equal(again.session_id, first.session_id);
  assert.equal(s.calls()[1].resumed, true); assert.equal(s.calls()[1].priorTurns, 1);
  const r = run(s, [...SAFE, "--resume", "no-such-session"], line("x"));
  assert.equal(r.status, 1); assert.match(events(r.stdout).find((x) => x.type === "result").result, /No conversation found/);
});

test("calls our MCP tools in the scripted order, asks the permission tool first for approve steps", () => {
  const s = setup();
  // A tiny stdio MCP server: tools company, send_email, approve (denies send_email).
  const server = join(s.root, "mcp.mjs");
  writeFileSync(server, `
import { createInterface } from "node:readline";
const rl = createInterface({ input: process.stdin });
const say = (o) => process.stdout.write(JSON.stringify(o) + "\\n");
rl.on("line", (l) => { const m = JSON.parse(l); if (m.id === undefined) return;
  if (m.method === "initialize") return say({ jsonrpc: "2.0", id: m.id, result: { protocolVersion: "2025-06-18", capabilities: { tools: {} }, serverInfo: { name: "gtm" } } });
  if (m.method === "tools/list") return say({ jsonrpc: "2.0", id: m.id, result: { tools: [{ name: "company" }, { name: "send_email" }, { name: "approve" }] } });
  if (m.method === "tools/call") { const n = m.params.name;
    const text = n === "company" ? "Profile: Acme sells rockets" : n === "approve" ? JSON.stringify({ behavior: m.params.arguments.tool_name.endsWith("send_email") ? "deny" : "allow", message: "The person said no" }) : "sent";
    return say({ jsonrpc: "2.0", id: m.id, result: { content: [{ type: "text", text }] } }); } });`);
  const cfg = join(s.root, "mcp.json");
  writeFileSync(cfg, JSON.stringify({ mcpServers: { gtm: { command: process.execPath, args: [server] } } }));
  writeFileSync(join(s.home, "script.json"), JSON.stringify({ answers: [{ match: "rockets", tools: [{ name: "company", args: {} }, { name: "send_email", args: { to: "$keywords" }, approve: true }], text: "Done." }] }));
  const r = run(s, [...SAFE, "--mcp-config", cfg, "--allowedTools", "mcp__gtm__company,mcp__gtm__send_email", "--permission-prompt-tool", "mcp__gtm__approve"], line("email them about rockets"));
  assert.equal(r.status, 0, r.stderr);
  const e = events(r.stdout);
  assert.deepEqual(e[0].tools.sort(), ["mcp__gtm__approve", "mcp__gtm__company", "mcp__gtm__send_email"]);
  const uses = e.filter((x) => x.type === "assistant" && x.message.content[0].type === "tool_use").map((x) => x.message.content[0].name);
  assert.deepEqual(uses, ["mcp__gtm__company", "mcp__gtm__send_email"]);
  const results = e.filter((x) => x.type === "user").map((x) => x.message.content[0]);
  assert.equal(results[0].content[0].text, "Profile: Acme sells rockets"); assert.equal(results[0].is_error, false);
  assert.equal(results[1].is_error, true); assert.match(results[1].content[0].text, /said no/);
});

test("built-in tools are never allowed, except the read-only web ones", () => {
  assert.deepEqual(claudeArgProblems(SAFE), []);
  assert.deepEqual(claudeArgProblems(["-p", "--tools", "WebSearch,WebFetch", "--strict-mcp-config", "--setting-sources=", "--mcp-config", "/x.json", "--allowedTools", "mcp__gtm,WebSearch,WebFetch"]), []);
  assert.deepEqual(claudeArgProblems([...SAFE, "--mcp-config", "/x.json", "--allowedTools", "mcp__gtm__company mcp__gtm__*", "--permission-prompt-tool", "mcp__gtm__approve", "--resume", "abc"]), []);
  for (const bad of [
    ["-p", "--output-format", "stream-json"],                                   // built-ins on by default
    [...SAFE, "--allowedTools", "Bash,mcp__gtm__company"],
    [...SAFE, "--allowedTools", "Read"],
    ["-p", "--tools", "WebSearch,Bash", "--strict-mcp-config"],
    ["-p", "--tools", "WebFetch", "--strict-mcp-config", "--allowedTools", "Write"],
    ["-p", "--tools", "WebSearch", "--strict-mcp-config", "--allowedTools", "NotebookEdit,Task"],
    ["-p", "--tools", "WebSearch", "--strict-mcp-config", "--add-dir", "/"],
    ["-p", "--tools", "Bash,Read", "--strict-mcp-config"],
    [...SAFE.filter((a) => a !== "--strict-mcp-config"), "--mcp-config", "/x.json"],
    SAFE.filter((a) => a !== "--setting-sources="),
    [...SAFE, "--dangerously-skip-permissions"],
    [...SAFE, "--permission-mode", "bypassPermissions"],
    [...SAFE, "--allowedTools", "mcp__other__tool"],
  ]) assert.notDeepEqual(claudeArgProblems(bad), [], bad.join(" "));
  // The fake refuses to run with unsafe arguments, so any walk through the real app fails loudly.
  const s = setup();
  const r = run(s, ["-p", "--output-format", "stream-json", "--allowedTools", "Bash"], line("hi"));
  assert.equal(r.status, 3); assert.match(r.stderr, /unsafe Claude Code arguments/);
  assert.deepEqual(codexArgProblems(["exec", "--json", "--ignore-user-config", "-s", "read-only", '-c', 'features.shell_tool=false', '-c', 'features.unified_exec=false', '-c', 'features.apps=false', '-c', 'features.plugins=false', '-c', 'features.computer_use=false', "-"]), []);
  assert.notDeepEqual(codexArgProblems(["exec", "--json", "-s", "read-only", "-"]), [], "own config + shell on");
  assert.notDeepEqual(codexArgProblems(["exec", "--full-auto", "-"]), []);
});

test("the OpenAI-style server answers, follows the step loop and injects faults", async () => {
  const s = setup();
  const { spawn } = await import("node:child_process");
  const p = spawn(process.execPath, [FAKE, "serve", "--port", "0", "--home", s.home, "--bin", s.bin]);
  const base = await new Promise((r) => p.stdout.on("data", (d) => { const m = /(http:\S+)\/v1/.exec(String(d)); if (m) r(m[1]); }));
  try {
    const ask = (body) => fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
    let r = await (await ask({ messages: [{ role: "user", content: "The person says: hello" }] })).json();
    assert.match(r.choices[0].message.content, /Hello!/);
    // Step loop: a tool first, then the answer.
    const system = 'Tools:\n- company {}: profile (looks)\nEach reply is only JSON: {"use": "<tool>", "args": {…}} or {"answer": "…"}';
    r = await (await ask({ messages: [{ role: "system", content: system }, { role: "user", content: "The person says: What do you know about my company?" }] })).json();
    assert.deepEqual(JSON.parse(r.choices[0].message.content), { use: "company", args: {} });
    r = await (await ask({ messages: [{ role: "system", content: system }, { role: "user", content: "The person says: What do you know about my company?\n\nWhat your tools gave back so far:\n[1] company {} → {}" }] })).json();
    assert.match(JSON.parse(r.choices[0].message.content).answer, /B2B/);
    await fetch(`${base}/__fault`, { method: "POST", body: JSON.stringify({ fault: "limit", times: 1 }) });
    assert.equal((await ask({ messages: [{ role: "user", content: "hi" }] })).status, 429);
    const list = await (await fetch(`${base}/__ai/list`)).json();
    assert.equal(list.find((x) => x.id === "claude").signedIn, true);
    assert.equal((await (await fetch(`${base}/__calls`)).json()).calls.length, 4);
  } finally { p.kill(); }
});

test("tool fields without a type are flagged", () => {
  assert.deepEqual(schemaProblems([{ name: "a", inputSchema: { type: "object", properties: { domains: { type: "array", items: { type: "string" } }, tier: { type: "integer" } } } }]), []);
  assert.deepEqual(schemaProblems([{ name: "abm_add_accounts", inputSchema: { type: "object", properties: { domains: {}, tier: {} } } }]), ["abm_add_accounts.domains has no type", "abm_add_accounts.tier has no type"]);
});

test("Codex: our tools are approved up front, or the real Codex refuses them", () => {
  const base = ["exec", "--json", "--ignore-user-config", "-s", "read-only", '-c', 'features.shell_tool=false', '-c', 'features.unified_exec=false', '-c', 'features.apps=false', '-c', 'features.plugins=false', '-c', 'features.computer_use=false', "-c", 'approval_policy="never"', "-c", 'mcp_servers.gtm.url="http://127.0.0.1:1/x"'];
  assert.notDeepEqual(codexArgProblems(base), []);
  assert.deepEqual(codexArgProblems([...base, "-c", 'mcp_servers.gtm.default_tools_approval_mode="approve"']), []);
});
