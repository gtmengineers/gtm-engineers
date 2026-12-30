#!/usr/bin/env node
// A stand-in for the person's AI, for tests: never calls a model, never costs anything. See README.md.
//
//   node fake-ai.mjs install <dir> [--home <state dir>]   write <dir>/claude and <dir>/codex (put <dir> first on PATH)
//   node fake-ai.mjs serve [--port 0] [--home <dir>] [--bin <dir>]   an OpenAI-style API (AI_BASE_URL=http://…/v1)
//   node fake-ai.mjs fault <name> [--times N] [--delay MS] [--home <dir>]   switch a fault on (name "none" = off)
//   node fake-ai.mjs check-args -- <claude args…>         is this Claude Code command safe? (exit 3 when not)
//   (as claude / codex)                                   Claude Code / Codex, recorded answers, faults on demand
//
// Faults: slow, silent, cut, exit, limit, signedout, error_success, malformed, retry (one api_retry, then fine),
// extra_usage (Claude's "Third-party apps now draw from your extra usage" on stderr, then the answer as usual).
// State (control.json, calls.jsonl, sessions/, script.json) lives in FAKE_AI_HOME, baked into the shims at install
// (the desktop runs CLIs with a cleared environment, so the shims can't rely on the caller's variables).
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:http";
import { appendFileSync, chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join, resolve } from "node:path";
import { randomUUID, createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { createInterface } from "node:readline";

const HERE = dirname(new URL(import.meta.url).pathname);
const FAULTS = ["none", "slow", "silent", "cut", "exit", "limit", "signedout", "error_success", "malformed", "retry", "extra_usage"];
/** Claude Code's own tools: none may ever be usable by the app's chat. */
export const BUILT_IN = ["Bash", "Read", "Edit", "MultiEdit", "Write", "Glob", "Grep", "LS", "NotebookEdit", "NotebookRead", "Task", "TodoWrite", "KillShell", "BashOutput", "SlashCommand", "Skill"];
/** The only built-ins a chat run may turn on: Claude Code's read-only web search and page reading. */
export const WEB = ["WebSearch", "WebFetch"];
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------------------------------------------------------------------------------------------------------- state

function opt(args, name, dflt) {
  const i = args.indexOf(name);
  return i >= 0 && i + 1 < args.length ? args[i + 1] : dflt;
}
const home = (args = []) => resolve(opt(args, "--home", process.env.FAKE_AI_HOME || join(tmpdir(), "fake-ai")));
function ensure(h) { mkdirSync(join(h, "sessions"), { recursive: true }); return h; }
function readJson(f, d) { try { return JSON.parse(readFileSync(f, "utf8")); } catch { return d; } }

/** The fault for this call (and use one of its "times"). With `only`, it waits for the ask that has those words: a
 *  background job must not use up the one slow answer a test is about to press Stop on. */
export function takeFault(h, ask = "") {
  const f = join(h, "control.json");
  const c = readJson(f, { fault: "none" });
  if (!c.fault || c.fault === "none") return { fault: "none" };
  if (c.only && !String(ask).includes(c.only)) return { fault: "none" };
  if (typeof c.times === "number") {
    if (c.times <= 0) return { fault: "none" };
    writeFileSync(f, JSON.stringify({ ...c, times: c.times - 1 }));
  }
  return c;
}
const peekFault = (h) => { const c = readJson(join(h, "control.json"), { fault: "none" }); return c.times === 0 ? "none" : c.fault || "none"; };
export function setFault(h, fault, times, delayMs, only) {
  if (!FAULTS.includes(fault)) throw new Error(`unknown fault ${fault}; one of ${FAULTS.join(", ")}`);
  writeFileSync(join(ensure(h), "control.json"), JSON.stringify({ fault, times: times ?? null, delayMs: delayMs ?? null, only: only ?? null }));
}
function log(h, entry) { appendFileSync(join(ensure(h), "calls.jsonl"), JSON.stringify({ at: new Date().toISOString(), ...entry }) + "\n"); }

// ---------------------------------------------------------------------------------------------------------- answers

const DEFAULT_SCRIPT = {
  answers: [
    { match: "^(hi|hello|hey)\\b", text: "Hello! I'm the fake AI. Ask me anything." },
    { match: "what do you know about my company", tools: [{ name: "company", args: {} }], text: "From your profile: you sell software to B2B teams." },
  ],
  default: "Fake answer {n}: I heard \"{ask}\".",
};
function script(h) { return readJson(join(h, "script.json"), null) || readJson(process.env.FAKE_AI_SCRIPT || "", null) || DEFAULT_SCRIPT; }

/** The last thing the person said, out of a whole prompt. */
export function askOf(prompt) {
  const p = String(prompt || "");
  const m = [...p.matchAll(/The person (?:now )?says:\s*([\s\S]*?)(?:\n\n|$)/g)].pop();
  if (m) return m[1].trim();
  const lines = p.trim().split("\n").filter((l) => l.trim());
  return (lines.pop() || "").trim();
}
const keywords = (ask) => ask.toLowerCase().replace(/[^a-z0-9 ]+/g, " ").split(/\s+/).filter((w) => w.length > 3 && !["what", "when", "where", "which", "does", "that", "this", "with", "about", "have", "your", "from", "they", "were", "will", "would", "there"].includes(w)).join(" ");
function counter(h) { const f = join(ensure(h), "count"); const n = (Number(readJson(f, 0)) || 0) + 1; writeFileSync(f, String(n)); return n; }

/** The scripted reply for an ask: { text, tools: [{name, args, approve}] }. */
export function answerFor(h, ask, extra = {}) {
  const s = script(h);
  const rule = (s.answers || []).find((r) => new RegExp(r.match, "i").test(ask));
  const n = counter(h);
  const fill = (t) => String(t).replaceAll("{n}", String(n)).replaceAll("{ask}", ask.slice(0, 120)).replaceAll("{turn}", String(extra.turn ?? 1));
  const sub = (v) => (typeof v === "string" ? v.replaceAll("$ask", ask).replaceAll("$keywords", keywords(ask)) : Array.isArray(v) ? v.map(sub) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, sub(x)])) : v);
  return { text: fill(rule?.text ?? s.default ?? DEFAULT_SCRIPT.default), tools: (rule?.tools || []).map((t) => ({ ...t, args: sub(t.args || {}) })), rule: rule?.match ?? null, pause: rule?.pause ?? null };
}

// ---------------------------------------------------------------------------------------------------------- argument policy

/** Why a Claude Code command line would let the model use built-in tools or skip permissions ([] = safe). */
export function claudeArgProblems(argv) {
  const out = [];
  const all = (name) => { const v = []; argv.forEach((a, i) => { if (a === name && i + 1 < argv.length) v.push(argv[i + 1]); else if (a.startsWith(name + "=")) v.push(a.slice(name.length + 1)); }); return v; };
  const list = (vals) => vals.flatMap((v) => v.split(/[,\s]+/)).map((x) => x.trim()).filter(Boolean);
  const tools = all("--tools");
  // --tools names the only built-ins on: none ("") or only the web ones.
  const onlyWeb = tools.length > 0 && list(tools).every((t) => WEB.includes(t));
  const disallowed = list([...all("--disallowedTools"), ...all("--disallowed-tools")]);
  const blocksAll = BUILT_IN.every((b) => disallowed.some((d) => d === b || d.startsWith(b + "(")));
  if (!onlyWeb && !blocksAll) out.push(`built-in tools are on (pass --tools "" or only ${WEB.join(",")}; got ${tools.length ? JSON.stringify(tools) : "no --tools"})`);
  if (tools.length && list(tools).some((t) => !WEB.includes(t))) out.push(`--tools turns on ${list(tools).filter((t) => !WEB.includes(t)).join(", ")}`);
  const allowed = list([...all("--allowedTools"), ...all("--allowed-tools")]);
  const bad = allowed.filter((t) => !(/^mcp__gtm(__[A-Za-z0-9_*-]+)?$/.test(t) || WEB.includes(t)));
  if (bad.length) out.push(`--allowedTools allows ${bad.join(", ")} (only mcp__gtm__*, WebSearch and WebFetch may be allowed)`);
  if (all("--mcp-config").length && !argv.includes("--strict-mcp-config")) out.push("--mcp-config without --strict-mcp-config (the person's own MCP servers would load)");
  if (argv.includes("--dangerously-skip-permissions") || argv.includes("--allow-dangerously-skip-permissions")) out.push("--dangerously-skip-permissions");
  if (all("--permission-mode").some((m) => /bypass|acceptEdits/i.test(m))) out.push(`--permission-mode ${all("--permission-mode").join(",")}`);
  if (all("--add-dir").length) out.push("--add-dir gives file access");
  // The person's own setup (global CLAUDE.md, settings, plugins, hooks) never loads.
  const sources = all("--setting-sources");
  if (!sources.length || sources.some((v) => v.trim())) out.push(`the person's own Claude Code setup loads (--setting-sources ${JSON.stringify(sources)})`);
  return out;
}
/** Tool fields an MCP server lists without a JSON type ([] = all typed). */
export function schemaProblems(tools) {
  const out = [];
  for (const t of tools) for (const [k, p] of Object.entries(t.inputSchema?.properties || {})) if (!p || typeof p.type !== "string") out.push(`${t.name}.${k} has no type`);
  return out;
}
export function codexArgProblems(argv) {
  const out = [];
  if (argv.includes("--dangerously-bypass-approvals-and-sandbox") || argv.includes("--yolo")) out.push("--dangerously-bypass-approvals-and-sandbox");
  if (argv.includes("--full-auto")) out.push("--full-auto");
  const s = opt(argv, "-s", opt(argv, "--sandbox", ""));
  if (argv.includes("exec") && s !== "read-only") out.push(`sandbox is ${s || "unset"} (must be read-only)`);
  if (argv.includes("exec") && !argv.includes("--ignore-user-config")) out.push("the person's own Codex config loads (their MCP servers, plugins)");
  for (const f of ["shell_tool", "unified_exec", "apps", "plugins", "computer_use"]) if (argv.includes("exec") && !argv.includes(`features.${f}=false`)) out.push(`Codex's ${f} is on`);
  // Like the real Codex: with approval_policy "never", an MCP server's tools are refused unless they're approved up front.
  const never = argv.includes('approval_policy="never"');
  for (const a of argv) {
    const m = a.match(/^mcp_servers\.([\w-]+)\.url=/);
    if (m && never && !argv.includes(`mcp_servers.${m[1]}.default_tools_approval_mode="approve"`)) out.push(`${m[1]}'s tools would be refused (approval_policy never without default_tools_approval_mode "approve")`);
  }
  return out;
}

// ---------------------------------------------------------------------------------------------------------- MCP client

/** The MCP servers in --mcp-config values (files or inline JSON). */
function mcpServers(values) {
  const out = {};
  for (const v of values) {
    const j = v.trim().startsWith("{") ? JSON.parse(v) : readJson(v, {});
    Object.assign(out, j.mcpServers || {});
  }
  return out;
}
class Mcp {
  constructor(name, cfg) { this.name = name; this.cfg = cfg; this.id = 0; this.waiting = new Map(); this.session = null; }
  async start() {
    if (this.cfg.type === "http" || this.cfg.url) { this.http = true; }
    else {
      this.proc = spawn(this.cfg.command, this.cfg.args || [], { env: { ...process.env, ...(this.cfg.env || {}) }, stdio: ["pipe", "pipe", "ignore"] });
      let buf = "";
      this.proc.stdout.on("data", (d) => {
        buf += d; let i;
        while ((i = buf.indexOf("\n")) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); try { const m = JSON.parse(l); const w = this.waiting.get(m.id); if (w) { this.waiting.delete(m.id); w(m); } } catch { /* not ours */ } }
      });
    }
    await this.rpc("initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "fake-claude", version: "0" } });
    await this.notify("notifications/initialized", {});
    const l = await this.rpc("tools/list", {});
    this.tools = (l.result?.tools || []).map((t) => t.name);
    this.listError = l.error ? String(l.error.message || JSON.stringify(l.error)).slice(0, 300) : null;
    // Like the real Claude Code, a field without a type gets lists and numbers sent as text ("[\"a\"]", "2"): flag it.
    this.schemaProblems = schemaProblems(l.result?.tools || []).map((p) => `${this.name}: ${p}`);
    return this;
  }
  async notify(method, params) {
    const msg = { jsonrpc: "2.0", method, params };
    if (this.http) await fetch(this.cfg.url, { method: "POST", headers: this.headers(), body: JSON.stringify(msg) }).catch(() => {});
    else this.proc.stdin.write(JSON.stringify(msg) + "\n");
  }
  headers() { return { "content-type": "application/json", accept: "application/json, text/event-stream", ...(this.cfg.headers || {}), ...(this.session ? { "mcp-session-id": this.session } : {}) }; }
  async rpc(method, params) {
    const id = ++this.id, msg = { jsonrpc: "2.0", id, method, params };
    if (this.http) {
      const r = await fetch(this.cfg.url, { method: "POST", headers: this.headers(), body: JSON.stringify(msg) });
      this.session = r.headers.get("mcp-session-id") || this.session;
      const t = await r.text();
      if ((r.headers.get("content-type") || "").includes("event-stream")) {
        for (const l of t.split("\n")) if (l.startsWith("data:")) { try { const m = JSON.parse(l.slice(5)); if (m.id === id) return m; } catch { /* next */ } }
        return { error: { message: "no answer in the event stream" } };
      }
      try { return JSON.parse(t); } catch { return { error: { message: t.slice(0, 200) } }; }
    }
    return new Promise((res) => { this.waiting.set(id, res); this.proc.stdin.write(JSON.stringify(msg) + "\n"); setTimeout(() => { if (this.waiting.delete(id)) res({ error: { message: "MCP server didn't answer in 60 s" } }); }, 60_000).unref(); });
  }
  async call(tool, args) { return this.rpc("tools/call", { name: tool, arguments: args }); }
  stop() { try { this.proc?.kill(); } catch { /* gone */ } }
}
const textOf = (res) => (res?.result?.content || []).filter((c) => c.type === "text").map((c) => c.text).join("\n") || res?.error?.message || "";

// ---------------------------------------------------------------------------------------------------------- Claude Code

async function readStdin() {
  if (process.stdin.isTTY) return "";
  let s = ""; for await (const c of process.stdin) s += c; return s;
}
const out = (o) => process.stdout.write(JSON.stringify(o) + "\n");

async function claude(argv, h) {
  if (argv.includes("--version") || argv[0] === "-v") { console.log("2.1.50 (Claude Code)"); return 0; }
  if (argv[0] === "auth" || argv[0] === "login" || argv[0] === "logout") {
    const signed = peekFault(h) !== "signedout";
    if (argv.includes("--json")) console.log(JSON.stringify({ loggedIn: signed, authMethod: signed ? "claude.ai" : "none" }));
    else console.log(signed ? "Logged in using Claude account" : "Not logged in. Run claude to log in.");
    return signed ? 0 : 1;
  }
  if (argv[0] === "usage" || argv[0] === "models") { console.log("{}"); return 0; }
  if (!argv.includes("-p") && !argv.includes("--print")) { console.error("fake claude: only -p (print mode) is faked"); return 2; }
  const problems = process.env.FAKE_AI_LAX ? [] : claudeArgProblems(argv);
  const format = opt(argv, "--output-format", "text"), inFormat = opt(argv, "--input-format", "text");
  let system = opt(argv, "--system-prompt", "") + (opt(argv, "--append-system-prompt", "") ? "\n" + opt(argv, "--append-system-prompt", "") : "");
  // stream-json: answered line by line as they come, like the real CLI (the app waits for each control_response
  // before it sends the message).
  const stdin = inFormat === "stream-json" ? "" : await readStdin();
  let prompt = "";
  let model = opt(argv, "--model", "sonnet");
  const stdinMcp = {};
  if (inFormat === "stream-json") {
    // Like the real CLI: control requests on stdin set the instructions (initialize), the model (set_model) and MCP
    // servers (mcp_set_servers), each answered with a control_response; user messages are the prompt.
    const rl = process.stdin.isTTY ? [] : createInterface({ input: process.stdin, crlfDelay: Infinity });
    for await (const l of rl) {
      let e; try { e = JSON.parse(l); } catch { continue; }
      if (e.type === "control_request") {
        const q = e.request || {};
        if (q.subtype === "initialize" && typeof q.systemPrompt === "string") system = q.systemPrompt;
        if (q.subtype === "set_model" && q.model) model = q.model;
        if (q.subtype === "mcp_set_servers") Object.assign(stdinMcp, q.servers || {});
        if (format === "stream-json") out({ type: "control_response", response: { subtype: "success", request_id: e.request_id, response: q.subtype === "mcp_set_servers" ? { added: Object.keys(q.servers || {}), removed: [], errors: {} } : {} } });
        continue;
      }
      const c = e.message?.content; prompt += (typeof c === "string" ? c : (c || []).filter((p) => p.type === "text").map((p) => p.text).join("\n")) + "\n";
    }
  } else {
    const i = argv.indexOf("-p") >= 0 ? argv.indexOf("-p") : argv.indexOf("--print");
    const pos = argv[i + 1] && !argv[i + 1].startsWith("--") ? argv[i + 1] : "";
    prompt = pos || stdin;
  }
  const fault = takeFault(h, prompt);
  const resume = opt(argv, "--resume", opt(argv, "-r", ""));
  let session = resume || opt(argv, "--session-id", "") || randomUUID();
  const sfile = join(ensure(h), "sessions", `${session.replace(/[^\w-]/g, "")}.json`);
  const prior = resume ? readJson(sfile, null) : { turns: [] };
  const ask = askOf(prompt);
  const entry = { mode: "claude", argv, ask, system, prompt, fault: fault.fault, session, resumed: !!resume, priorTurns: prior?.turns?.length ?? 0, problems };
  if (problems.length) {
    log(h, { ...entry, refused: true });
    console.error(`fake-ai: unsafe Claude Code arguments: ${problems.join("; ")}`);
    return 3;
  }
  const result = (o) => out({ type: "result", subtype: "success", is_error: false, duration_ms: 12, duration_api_ms: 10, num_turns: 1, session_id: session, total_cost_usd: 0, usage: { input_tokens: prompt.length >> 2, output_tokens: 20 }, ...o });
  const stream = format === "stream-json";
  if (resume && !prior) {
    log(h, { ...entry, error: "no session" });
    if (stream || format === "json") result({ subtype: "error_during_execution", is_error: true, result: `No conversation found with session ID: ${resume}` });
    else console.error(`No conversation found with session ID: ${resume}`);
    return 1;
  }
  const { text, tools, pause } = answerFor(h, ask, { turn: (prior?.turns?.length ?? 0) + 1 });
  // Like the real CLI, the session is on disk from its start: a run killed mid-answer (Stop, a crash) can be resumed.
  writeFileSync(sfile, JSON.stringify({ turns: [...(prior?.turns || []), { ask, answer: null }] }));
  const mcp = [];
  const servers = { ...mcpServers([...argv.keys()].filter((i) => argv[i] === "--mcp-config").map((i) => argv[i + 1]).filter(Boolean)), ...stdinMcp };
  if (Object.keys(stdinMcp).length && !argv.includes("--strict-mcp-config")) problems.push("MCP servers on stdin without --strict-mcp-config (the person's own MCP servers would load)");
  for (const [name, cfg] of Object.entries(servers)) {
    try { mcp.push(await new Mcp(name, cfg).start()); } catch (e) { mcp.push({ name, failed: String(e), tools: [] }); }
  }
  const mcpTools = mcp.flatMap((m) => (m.tools || []).map((t) => `mcp__${m.name}__${t}`));
  const untyped = process.env.FAKE_AI_LAX ? [] : mcp.flatMap((m) => m.schemaProblems || []);
  if (untyped.length) {
    for (const m of mcp) m.stop?.();
    log(h, { ...entry, refused: true, problems: [...problems, ...untyped] });
    console.error(`fake-ai: untyped tool fields (Claude Code would send lists and numbers as text): ${untyped.slice(0, 5).join("; ")}`);
    return 3;
  }
  if (stream) out({ type: "system", subtype: "init", session_id: session, cwd: process.cwd(), model, tools: mcpTools, mcp_servers: mcp.map((m) => ({ name: m.name, status: m.failed ? "failed" : "connected" })), permissionMode: "default", apiKeySource: "none" });
  entry.mcp = mcp.map((m) => ({ name: m.name, failed: m.failed || null, tools: (m.tools || []).length, error: m.listError || null }));
  const done = (code) => { for (const m of mcp) m.stop?.(); return code; };
  // ---- faults that end before an answer
  if (fault.fault === "silent") { log(h, { ...entry, answer: null }); await sleep(10 * 60_000); return done(0); }
  if (fault.fault === "exit") { log(h, { ...entry, answer: null }); console.error("Error: fake-ai: the CLI stopped unexpectedly"); return done(1); }
  if (fault.fault === "malformed") { log(h, { ...entry, answer: null }); process.stdout.write('{"type":"assistant","message":{"content":[{"type":"text","te\nnot json at all\n{"type":"result","is_err'); return done(0); }
  if (fault.fault === "limit" || fault.fault === "signedout" || fault.fault === "error_success") {
    const msg = fault.fault === "limit" ? `Claude AI usage limit reached|${Math.floor(Date.now() / 1000) + 3600}` : fault.fault === "signedout" ? "Invalid API key · Please run /login" : 'API Error: 500 {"type":"error","error":{"type":"api_error","message":"Internal server error"}}';
    log(h, { ...entry, answer: null, error: msg });
    if (stream || format === "json") (stream ? result : (o) => out({ type: "result", ...o, session_id: session }))({ subtype: "success", is_error: true, result: msg });
    else console.log(msg);
    return done(fault.fault === "error_success" ? 0 : 1);
  }
  if (fault.fault === "extra_usage") console.error("Third-party apps now draw from your extra usage. See claude.ai/settings/usage");
  if (fault.fault === "retry" && stream) out({ type: "system", subtype: "api_retry", attempt: 1, max_retries: 10, retry_delay_ms: 500, error_status: 529, error: "overloaded_error", session_id: session });
  // ---- scripted tool calls through the MCP servers
  const permTool = opt(argv, "--permission-prompt-tool", "");
  const toolLog = [];
  for (const step of tools) {
    const full = step.name.startsWith("mcp__") ? step.name : `mcp__gtm__${step.name}`;
    const [, server, bare] = full.match(/^mcp__([^_]+(?:_[^_]+)*?)__(.+)$/) || [];
    const m = mcp.find((x) => x.name === server && !x.failed);
    if (!m) continue; // no such server here (the old step loop gets the text answer only)
    const id = `toolu_${randomUUID().replace(/-/g, "").slice(0, 20)}`;
    // As the real CLI with partial messages: the call's block starts first, its input is written (writeMs: how long
    // the model takes over it), then the whole message with the call.
    if (step.say && stream && argv.includes("--include-partial-messages")) {
      // Said before the call, as the real CLI does ("I'm checking your posts."): a message of its own.
      out({ type: "stream_event", event: { type: "message_start" }, session_id: session });
      out({ type: "stream_event", event: { type: "content_block_delta", index: 0, delta: { type: "text_delta", text: step.say } }, session_id: session });
      if (step.sayMs) await sleep(step.sayMs);
    }
    if (stream && argv.includes("--include-partial-messages")) out({ type: "stream_event", event: { type: "content_block_start", index: 0, content_block: { type: "tool_use", id, name: full, input: {} } }, session_id: session });
    if (step.writeMs) await sleep(step.writeMs);
    if (stream) out({ type: "assistant", message: { id: `msg_${id}`, role: "assistant", model: "fake", content: [{ type: "tool_use", id, name: full, input: step.args }] }, session_id: session });
    if (step.runMs) await sleep(step.runMs);
    let res, isError = false;
    if (step.approve && permTool) {
      const pm = permTool.match(/^mcp__(.+?)__(.+)$/);
      const pserver = mcp.find((x) => x.name === pm?.[1]);
      const p = pserver ? await pserver.call(pm[2], { tool_name: full, input: step.args, tool_use_id: id }) : { error: { message: "no permission tool" } };
      let verdict = {}; try { verdict = JSON.parse(textOf(p)); } catch { /* deny */ }
      if (verdict.behavior !== "allow") { isError = true; res = { result: { content: [{ type: "text", text: verdict.message || "Permission denied" }] } }; }
    }
    if (!res) {
      if (!m.tools.includes(bare)) { isError = true; res = { error: { message: `No such tool available: ${full}` } }; }
      else { res = await m.call(bare, step.args); isError = !!res.error || !!res.result?.isError; }
    }
    toolLog.push({ name: full, args: step.args, result: textOf(res), isError });
    if (stream) out({ type: "user", message: { role: "user", content: [{ tool_use_id: id, type: "tool_result", content: [{ type: "text", text: textOf(res) }], is_error: isError }] }, session_id: session });
  }
  // ---- the answer, streamed
  const words = text.match(/\S+\s*/g) || [text];
  const per = fault.fault === "slow" ? Math.max(50, Math.floor((fault.delayMs ?? 20_000) / words.length)) : 0;
  const partial = argv.includes("--include-partial-messages");
  if (stream && partial && tools.some((x) => x.say)) out({ type: "stream_event", event: { type: "message_start" }, session_id: session });
  for (let i = 0; i < words.length; i++) {
    if (fault.fault === "cut" && i >= Math.ceil(words.length / 2)) {
      log(h, { ...entry, tools: toolLog, answer: null, cut: words.slice(0, i).join("") });
      process.kill(process.pid, "SIGKILL"); // dies mid-answer, as a crash or a kill would
    }
    if (stream && partial) out({ type: "stream_event", event: { type: "content_block_delta", index: 0, delta: { type: "text_delta", text: words[i] } }, session_id: session });
    if (per) await sleep(per);
    if (pause && i + 1 === pause.after) await sleep(pause.ms); // stops for a moment partway, as a real answer does
  }
  if (fault.fault === "cut") { log(h, { ...entry, answer: null }); process.kill(process.pid, "SIGKILL"); }
  const schema = argv.includes("--json-schema");
  if (stream) out({ type: "assistant", message: { id: `msg_${randomUUID()}`, role: "assistant", model: "fake", content: [{ type: "text", text }] }, session_id: session });
  if (stream) result({ result: text, num_turns: 1 + toolLog.length, ...(schema ? { structured_output: { text, tool_calls: [] } } : {}) });
  else if (format === "json") out({ type: "result", subtype: "success", is_error: false, result: text, session_id: session, ...(schema ? { structured_output: { text, tool_calls: [] } } : {}) });
  else console.log(text);
  writeFileSync(sfile, JSON.stringify({ turns: [...(prior?.turns || []), { ask, answer: text }] }));
  log(h, { ...entry, tools: toolLog, answer: text });
  return done(0);
}

// ---------------------------------------------------------------------------------------------------------- Codex

async function codex(argv, h) {
  if (argv.includes("--version")) { console.log("codex-cli 0.80.0"); return 0; }
  if (argv[0] === "login") {
    const signed = peekFault(h) !== "signedout";
    console.log(signed ? "Logged in using ChatGPT" : "Not logged in"); return signed ? 0 : 1;
  }
  if (argv[0] === "debug" && argv[1] === "models") { console.log(JSON.stringify({ models: [{ slug: "gpt-fake", display_name: "GPT Fake", description: "Everyday work", priority: 1 }] })); return 0; }
  if (argv[0] !== "exec") { console.error("fake codex: only exec is faked"); return 2; }
  const problems = process.env.FAKE_AI_LAX ? [] : codexArgProblems(argv);
  const prompt = argv[argv.length - 1] === "-" ? await readStdin() : argv[argv.length - 1];
  // `exec … resume <thread> -`, as the app resumes a chat's session.
  const ri = argv.indexOf("resume");
  const resume = ri > 0 ? argv[ri + 1] : "";
  const fault = takeFault(h, prompt), ask = askOf(prompt), thread = resume || randomUUID();
  const sfile = join(ensure(h), "sessions", `codex-${thread.replace(/[^\w-]/g, "")}.json`);
  const prior = resume ? readJson(sfile, null) : { turns: [] };
  const entry = { mode: "codex", argv, ask, prompt, fault: fault.fault, problems, session: thread, resumed: !!resume, priorTurns: prior?.turns?.length ?? 0 };
  if (problems.length) { log(h, { ...entry, refused: true }); console.error(`fake-ai: unsafe Codex arguments: ${problems.join("; ")}`); return 3; }
  if (resume && !prior) { log(h, { ...entry, error: "no session" }); console.error(`Error: thread/resume: thread/resume failed: no rollout found for thread id ${resume} (code -32600)`); return 1; }
  out({ type: "thread.started", thread_id: thread });
  writeFileSync(sfile, JSON.stringify({ turns: [...(prior?.turns || []), { ask, answer: null }] }));
  if (fault.fault === "silent") { await sleep(10 * 60_000); return 0; }
  if (fault.fault === "exit") { console.error("ERROR: fake-ai: codex stopped"); log(h, entry); return 1; }
  if (fault.fault === "limit") { out({ type: "error", message: "You've hit your usage limit. Try again later." }); log(h, entry); return 1; }
  if (fault.fault === "signedout") { console.error("Not logged in. Run codex login (401 Unauthorized)"); log(h, entry); return 1; }
  if (fault.fault === "malformed") { process.stdout.write("{\"type\":\"item.comp\nnope\n"); log(h, entry); return 0; }
  const { text, tools } = answerFor(h, ask, { turn: (prior?.turns?.length ?? 0) + 1 });
  // Our MCP server, from -c mcp_servers.<name>.url / bearer_token_env_var, as the real Codex reads them.
  const conf = {};
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] !== "-c") continue;
    const m = /^mcp_servers\.([\w-]+)\.(url|bearer_token_env_var)=(.*)$/.exec(argv[i + 1] || "");
    if (m) { let v = m[3]; try { v = JSON.parse(v); } catch { /* bare */ } (conf[m[1]] ||= {})[m[2]] = v; }
  }
  const mcp = [];
  for (const [name, c] of Object.entries(conf)) {
    if (!c.url) continue;
    const token = c.bearer_token_env_var ? process.env[c.bearer_token_env_var] : "";
    try { mcp.push(await new Mcp(name, { url: c.url, headers: token ? { authorization: `Bearer ${token}` } : {} }).start()); } catch (e) { mcp.push({ name, failed: String(e), tools: [] }); }
  }
  entry.mcp = mcp.map((m) => ({ name: m.name, failed: m.failed || null, tools: (m.tools || []).length, error: m.listError || null }));
  const toolLog = [];
  let item = 0;
  for (const step of tools) {
    const bare = step.name.replace(/^mcp__[^_]+(?:_[^_]+)*?__/, "");
    const m = mcp.find((x) => !x.failed && x.tools.includes(bare));
    if (!m) continue;
    const id = `item_${item++}`;
    out({ type: "item.started", item: { id, type: "mcp_tool_call", server: m.name, tool: bare, arguments: step.args, status: "in_progress" } });
    const res = await m.call(bare, step.args);
    const isError = !!res.error || !!res.result?.isError;
    toolLog.push({ name: bare, args: step.args, result: textOf(res), isError });
    out({ type: "item.completed", item: { id, type: "mcp_tool_call", server: m.name, tool: bare, arguments: step.args, result: res.result ?? null, error: res.error ?? null, status: isError ? "failed" : "completed" } });
  }
  for (const x of mcp) x.stop?.();
  if (fault.fault === "slow") await sleep(fault.delayMs ?? 20_000);
  if (fault.fault === "cut") { out({ type: "item.started", item: { type: "agent_message" } }); log(h, { ...entry, tools: toolLog }); process.kill(process.pid, "SIGKILL"); }
  out({ type: "item.completed", item: { id: `item_${item}`, type: "agent_message", text } });
  out({ type: "turn.completed", usage: { input_tokens: prompt.length >> 2, output_tokens: 20 } });
  const o = opt(argv, "-o", opt(argv, "--output-last-message", ""));
  if (o) writeFileSync(o, text);
  writeFileSync(sfile, JSON.stringify({ turns: [...(prior?.turns || []), { ask, answer: text }] }));
  log(h, { ...entry, tools: toolLog, answer: text });
  return 0;
}

// ---------------------------------------------------------------------------------------------------------- OpenAI-style server

/** The app's step-loop protocol ({"use": tool} / {"answer": …}): the next scripted tool not yet used, else the answer. */
function stepReply(system, prompt, a) {
  if (!/\{"use":/.test(system)) return a.text;
  const used = [...String(prompt).matchAll(/\[\d+\] ([\w.]+) /g)].map((m) => m[1]);
  const listed = [...String(system).matchAll(/^- ([\w.]+) /gm)].map((m) => m[1]);
  const next = a.tools.map((t) => ({ ...t, name: t.name.replace(/^mcp__gtm__/, "") })).find((t) => listed.includes(t.name) && !used.includes(t.name));
  return JSON.stringify(next ? { use: next.name, args: next.args } : { answer: a.text });
}

function serve(args) {
  const h = ensure(home(args));
  const bin = opt(args, "--bin", process.env.FAKE_AI_BIN || "");
  const server = createServer(async (req, res) => {
    const body = await new Promise((r) => { let s = ""; req.on("data", (c) => (s += c)); req.on("end", () => r(s)); });
    const json = (code, o) => { res.writeHead(code, { "content-type": "application/json" }); res.end(JSON.stringify(o)); };
    const url = new URL(req.url, "http://x");
    if (url.pathname === "/__fault") {
      if (req.method === "POST") { const b = JSON.parse(body || "{}"); try { setFault(h, b.fault || "none", b.times, b.delayMs, b.only); } catch (e) { return json(400, { error: String(e.message) }); } }
      return json(200, readJson(join(h, "control.json"), { fault: "none" }));
    }
    if (url.pathname === "/__calls") {
      const lines = existsSync(join(h, "calls.jsonl")) ? readFileSync(join(h, "calls.jsonl"), "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)) : [];
      return json(200, { calls: lines.slice(-Number(url.searchParams.get("last") || 1e9)) });
    }
    if (url.pathname === "/__reset") { writeFileSync(join(h, "calls.jsonl"), ""); setFault(h, "none"); return json(200, { ok: true }); }
    if (url.pathname === "/__script" && req.method === "POST") { writeFileSync(join(h, "script.json"), body); return json(200, { ok: true }); }
    // What the Mac app's AI list would say, asked of the installed fake CLI the way the app asks (version, sign-in).
    if (url.pathname === "/__ai/list") {
      const rows = [];
      for (const [id, name, cmd] of [["claude", "Claude Code", ["auth", "status", "--json"]], ["codex", "Codex", ["login", "status"]]]) {
        const p = bin && join(bin, id);
        if (!p || !existsSync(p)) { rows.push({ id, name, kind: "cli", installed: false, signedIn: false, line: "Not installed", version: "", models: [] }); continue; }
        let version = "", signedIn = false;
        try { version = execFileSync(p, ["--version"], { encoding: "utf8" }).trim().split(/\s+/)[id === "claude" ? 0 : 1] || ""; } catch { /* none */ }
        try { const o = execFileSync(p, cmd, { encoding: "utf8" }); signedIn = id === "claude" ? JSON.parse(o).loggedIn === true : /logged in/i.test(o) && !/not logged in/i.test(o); } catch { signedIn = false; }
        rows.push({ id, name, kind: "cli", installed: true, signedIn, line: signedIn ? (id === "claude" ? "On your Claude plan" : "On your ChatGPT plan") : "Sign in to use it", version,
          models: id === "claude" ? [{ id: "opus", name: "Claude Opus", tier: "deep" }, { id: "sonnet", name: "Claude Sonnet", tier: "everyday" }, { id: "haiku", name: "Claude Haiku", tier: "quick" }] : [{ id: "gpt-fake", name: "GPT Fake", tier: "everyday" }] });
      }
      return json(200, rows);
    }
    if (url.pathname.endsWith("/models")) return json(200, { object: "list", data: [{ id: "auto", object: "model" }, { id: "auto-fast", object: "model" }] });
    if (!url.pathname.endsWith("/chat/completions")) return json(404, { error: { message: "not found" } });
    let b; try { b = JSON.parse(body); } catch { return json(400, { error: { message: "bad json" } }); }
    const msgs = b.messages || [];
    const flat = (c) => (typeof c === "string" ? c : (c || []).map((p) => p.text || "").join("\n"));
    const system = msgs.filter((m) => m.role === "system").map((m) => flat(m.content)).join("\n");
    const prompt = msgs.filter((m) => m.role !== "system").map((m) => flat(m.content)).join("\n\n");
    const lastUser = flat([...msgs].reverse().find((m) => m.role === "user")?.content);
    const ask = askOf(lastUser);
    const fault = takeFault(h);
    const entry = { mode: "serve", ask, system, prompt, fault: fault.fault, model: b.model, stream: !!b.stream };
    if (fault.fault === "silent") { log(h, entry); return; /* never answers */ }
    if (fault.fault === "exit") { log(h, entry); return json(500, { error: { message: "fake-ai: the AI stopped (exit 1)" } }); }
    if (fault.fault === "limit") { log(h, entry); return json(429, { error: { message: "Claude Code hit its limit: usage limit reached" } }); }
    if (fault.fault === "signedout") { log(h, entry); return json(401, { error: { message: "Claude Code needs you to sign in again (not logged in)" } }); }
    if (fault.fault === "malformed") { log(h, entry); res.writeHead(200, { "content-type": "application/json" }); return res.end('{"choices":[{"message":{"content":"half'); }
    if (fault.fault === "error_success") { log(h, entry); return json(200, { id: "x", object: "chat.completion", choices: [{ index: 0, finish_reason: "stop", message: { role: "assistant", content: "" } }] }); }
    if (fault.fault === "retry") await sleep(500);
    const a = answerFor(h, ask);
    const content = stepReply(system, prompt, a);
    if (fault.fault === "slow") await sleep(fault.delayMs ?? 20_000);
    log(h, { ...entry, answer: content });
    const id = "chatcmpl-" + createHash("sha1").update(content + Date.now()).digest("hex").slice(0, 12);
    if (b.stream) {
      res.writeHead(200, { "content-type": "text/event-stream" });
      const parts = content.match(/.{1,12}/gs) || [""];
      for (let i = 0; i < parts.length; i++) {
        if (fault.fault === "cut" && i >= parts.length / 2) { res.destroy(); return; }
        res.write(`data: ${JSON.stringify({ id, choices: [{ index: 0, delta: { content: parts[i] } }] })}\n\n`);
      }
      return res.end("data: [DONE]\n\n");
    }
    const full = JSON.stringify({ id, object: "chat.completion", model: b.model || "fake", choices: [{ index: 0, finish_reason: "stop", message: { role: "assistant", content } }], usage: { prompt_tokens: prompt.length >> 2, completion_tokens: 20 } });
    if (fault.fault === "cut") { res.writeHead(200, { "content-type": "application/json", "content-length": String(full.length) }); res.write(full.slice(0, full.length >> 1)); return setTimeout(() => res.destroy(), 50); }
    res.writeHead(200, { "content-type": "application/json" }); res.end(full);
  });
  server.listen(Number(opt(args, "--port", "0")), "127.0.0.1", () => console.log(`fake-ai ready on http://127.0.0.1:${server.address().port}/v1 (state ${h})`));
}

// ---------------------------------------------------------------------------------------------------------- install

function install(args) {
  const dir = resolve(args[1] || "");
  if (!args[1]) throw new Error("install <dir>");
  const h = ensure(home(args));
  mkdirSync(dir, { recursive: true });
  for (const name of ["claude", "codex"]) {
    const f = join(dir, name);
    writeFileSync(f, `#!/bin/sh\n# fake ${name} for tests (tools/fake-ai)\nFAKE_AI_HOME=${JSON.stringify(h)} FAKE_AI_AS=${name} exec ${JSON.stringify(process.execPath)} ${JSON.stringify(join(HERE, "fake-ai.mjs"))} "$@"\n`);
    chmodSync(f, 0o755);
  }
  console.log(`fake claude and codex in ${dir} (state ${h}); put it first on PATH`);
}

// ---------------------------------------------------------------------------------------------------------- main

const argv = process.argv.slice(2);
const as = process.env.FAKE_AI_AS || basename(process.argv[1]).replace(/\.mjs$/, "");
const isMain = process.argv[1] && resolve(process.argv[1]) === resolve(new URL(import.meta.url).pathname);
if (isMain || process.env.FAKE_AI_AS) {
  const h = ensure(home(argv));
  const run = async () => {
    if (as === "claude") return claude(argv, h);
    if (as === "codex") return codex(argv, h);
    switch (argv[0]) {
      case "install": install(argv); return 0;
      case "serve": serve(argv); return null;
      case "fault": setFault(h, argv[1] || "none", opt(argv, "--times") ? Number(opt(argv, "--times")) : undefined, opt(argv, "--delay") ? Number(opt(argv, "--delay")) : undefined); console.log(`fault ${argv[1] || "none"} on`); return 0;
      case "check-args": { const a = argv.slice(argv.indexOf("--") + 1); const p = claudeArgProblems(a); console.log(p.length ? p.join("\n") : "safe"); return p.length ? 3 : 0; }
      default: console.error("usage: fake-ai.mjs install <dir> | serve [--port N] | fault <name> | check-args -- <args>"); return 2;
    }
  };
  run().then((c) => { if (c !== null) process.exitCode = c; }, (e) => { console.error(`fake-ai: ${e.stack || e}`); process.exitCode = 2; });
}
