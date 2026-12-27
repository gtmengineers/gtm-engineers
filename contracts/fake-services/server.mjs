// Stand-ins for the outside services the 17 "node" routes reach (contracts/routes.csv column 8), for contract
// recording and replay only. Listens on 127.0.0.1 only; deterministic answers (counters, never clocks or randomness in
// ids); every request it gets is appended to a jsonl log (method, path, headers it cares about, body).
//
//   FAKE_PORT=3798 FAKE_LOG=/path/requests.jsonl node contracts/fake-services/server.mjs
//
// Each service sits under its own prefix; contracts/fake-env.txt points the apps' *_BASE_URL / *_HOST there:
//   /openmail     OpenMail (press desk mail): pods, inboxes, send, cold limits
//   /instantly    Instantly API v2 (workspaces/current, accounts, campaigns, leads, webhooks)
//   /smartlead    Smartlead API v1 (campaigns, email-accounts)
//   /nango        Nango (connect sessions, integrations, connections, proxy to the customer's HubSpot)
//   /ai           OpenAI-compatible Chat Completions (the server's AI writer)
//   /treg         the data gateway: always refuses (no data is ever served; a call here is a finding)
// Anything else: 404 JSON, logged.
import { createServer } from "node:http";
import { appendFileSync, mkdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const port = Number(process.env.FAKE_PORT ?? 3798);
const log = process.env.FAKE_LOG ?? join(dirname(fileURLToPath(import.meta.url)), "requests.jsonl");
mkdirSync(dirname(log), { recursive: true });

let n = 0;
const counters = new Map();
const next = (k) => { const v = (counters.get(k) ?? 0) + 1; counters.set(k, v); return String(v).padStart(4, "0"); };

// The press desk's answer for any company: same ids on every run, so recorded and replayed bodies match.
const AI_ANSWER = "We moved our contract records out of shared spreadsheets last year. The biggest change was that renewals stopped slipping, because every contract now has an owner and a reminder. Our legal team reviews new terms in one place instead of chasing email threads.";

function json(res, status, body, headers = {}) {
  const text = body === undefined ? "" : JSON.stringify(body);
  res.writeHead(status, { "content-type": "application/json", ...headers });
  res.end(text);
}

function openmail(method, path, query, body, headers) {
  if (method === "POST" && path === "/v1/pods") return [201, { id: "pod_contract_0001", clientId: body?.clientId ?? null }];
  if (method === "GET" && path.startsWith("/v1/pods/")) return [200, { id: "pod_contract_0001", clientId: decodeURIComponent(path.slice(9)) }];
  if (method === "GET" && path === "/v1/inboxes") return [200, { data: [] }];
  if (method === "POST" && path === "/v1/inboxes") return [201, { id: "inb_contract_0001", podId: body?.podId ?? null, address: "acme-press-desk@desk.openmail.example", displayName: body?.displayName ?? null }];
  const send = path.match(/^\/v1\/inboxes\/([^/]+)\/send$/);
  if (method === "POST" && send) return [200, { messageId: `om_msg_${next("send")}`, threadId: `om_thr_${next("thread")}`, status: "queued" }];
  if (method === "GET" && path === "/v1/limits/cold") return [200, { resetsAt: "2030-01-01T00:00:00.000Z", account: { remaining: 40 }, inbox: { remaining: 20 } }];
  return null;
}

const INSTANTLY_CAMPAIGNS = [
  { id: "f0000000-0000-4000-8000-000000000001", name: "Fake Q4 outbound", status: 1 },
  { id: "f0000000-0000-4000-8000-000000000002", name: "Fake hiring signals", status: 2 },
];
function instantly(method, path, query, body) {
  if (method === "GET" && path === "/workspaces/current") return [200, { id: "ws_fake", name: "Fake Instantly workspace" }];
  if (method === "GET" && path === "/accounts") return [200, { items: [{ email: "maya@fake-sender.example", status: 1, warmup_status: 1, daily_limit: 30 }] }];
  if (method === "GET" && path === "/campaigns") return [200, { items: INSTANTLY_CAMPAIGNS }];
  if (method === "POST" && path === "/campaigns") return [200, { id: `f0000000-0000-4000-8000-1${next("icamp").padStart(11, "0")}`, name: body?.name ?? "Fake" }];
  if (method === "POST" && path === "/leads/list") return [200, { items: [] }];
  if (method === "GET" && path === "/webhooks") return [200, { items: [] }];
  if (method === "POST" && path === "/webhooks") return [200, { id: `wh_${next("hook")}` }];
  return [200, {}];
}

function smartlead(method, path, query) {
  if (!query.get("api_key")) return [401, { message: "no api_key" }];
  if (method === "GET" && path === "/campaigns") return [200, [{ id: 9001, name: "Fake Smartlead campaign" }]];
  if (method === "GET" && path.startsWith("/email-accounts")) return [200, [{ id: 1, from_email: "tom@fake-sender.example" }]];
  return [200, {}];
}

function nango(method, path, query, body) {
  if (method === "POST" && path === "/connect/sessions") return [200, { data: { token: `nango_session_${next("session")}`, expires_at: "2030-01-01T00:00:00.000Z" } }];
  if (method === "GET" && path === "/integrations") return [200, { data: [{ unique_key: "hubspot", provider: "hubspot" }] }];
  if (method === "GET" && (path === "/connection" || path === "/connections")) return [200, { connections: [] }];
  if (path.startsWith("/proxy/")) {
    // The customer's HubSpot through Nango's proxy: property creation and batch updates say yes; lists are empty.
    if (method === "GET") return [200, { results: [], paging: null }];
    return [200, { status: "COMPLETE", results: [] }];
  }
  return [200, {}];
}

function ai(method, path, query, body) {
  if (method === "POST" && path === "/v1/chat/completions") {
    const content = body?.response_format?.type === "json_object" ? "{}" : AI_ANSWER;
    return [200, { id: `chatcmpl-fake-${next("ai")}`, object: "chat.completion", model: body?.model ?? "fake-model",
      choices: [{ index: 0, finish_reason: "stop", message: { role: "assistant", content } }], usage: { prompt_tokens: 1, completion_tokens: 1, total_tokens: 2 } }];
  }
  if (method === "GET" && path === "/v1/models") return [200, { data: [{ id: "fake-model" }] }];
  return null;
}

const SERVICES = { openmail, instantly, smartlead, nango, ai, treg: () => [401, { error: "fake gateway: no data here" }] };
// Instantly's real base carries /api/v2, Smartlead's /api/v1: strip them so handlers see the documented paths.
const STRIP = { instantly: "/api/v2", smartlead: "/api/v1" };

const server = createServer((req, res) => {
  const chunks = [];
  req.on("data", (c) => chunks.push(c));
  req.on("end", () => {
    const raw = Buffer.concat(chunks).toString("utf8");
    const u = new URL(req.url ?? "/", "http://127.0.0.1");
    const [, svc = "", ...rest] = u.pathname.split("/");
    let path = `/${rest.join("/")}`;
    if (STRIP[svc] && path.startsWith(STRIP[svc])) path = path.slice(STRIP[svc].length) || "/";
    let body = null; try { body = raw ? JSON.parse(raw) : null; } catch { body = null; }
    const handler = SERVICES[svc];
    const out = handler ? handler(req.method, path, u.searchParams, body, req.headers) : null;
    const [status, answer] = out ?? [404, { error: `fake services: nothing at ${req.method} ${u.pathname}` }];
    appendFileSync(log, JSON.stringify({
      n: ++n, service: svc || null, method: req.method, path: u.pathname + u.search, status,
      headers: Object.fromEntries(["idempotency-key", "connection-id", "provider-config-key", "content-type"].filter((h) => req.headers[h]).map((h) => [h, req.headers[h]])),
      auth: req.headers.authorization ? "present" : null, body: raw.length > 20_000 ? `${raw.slice(0, 20_000)}…` : raw,
    }) + "\n");
    json(res, status, answer);
  });
});
server.listen(port, "127.0.0.1", () => {
  appendFileSync(log, JSON.stringify({ started: true, port, pid: process.pid }) + "\n");
  console.log(`fake services on http://127.0.0.1:${port} (log ${log})`);
});
const stop = () => server.close(() => process.exit(0));
process.on("SIGTERM", stop);
process.on("SIGINT", stop);
