// The 17 routes that touch an outside service (contracts/routes.csv column 8 = node), recorded against the fake
// services (contracts/fake-services/server.mjs, contracts/fake-env.txt). Needs a build started with FAKE_SERVICES=1:
// the fake keys below only work there, and seed.sql gives the workspace a fixed id and an active path site.
// Not part of the default run's expectations: `node contracts/requests/run.mjs --base … unrecorded`.
//
// Signed webhooks are signed here with the fake secrets. OpenMail, Lob and Goody signatures carry a timestamp with a
// 5-minute window, so they come last and the recording must be replayed right away.
import { createHmac } from "node:crypto";

const WS = "c0de0000-0000-4000-8000-00000000fa4e";                // seed.sql
const SITE = "www.contract-test.example";                         // seed.sql: active path site at /resources
const EDGE_KEY = "edge-test-key";
const NANGO_SECRET = "nango-test-secret";
const OPENMAIL_SECRET = "om-test-webhook-secret";
const INBOX = "inb_contract_0001";                                // the fake OpenMail's inbox id
const hmac = (key, data, enc = "hex") => createHmac("sha256", key).update(data).digest(enc);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const form = (o) => new URLSearchParams(o).toString();
const FORM = { "content-type": "application/x-www-form-urlencoded" };
// A 1x1 PNG.
const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==", "base64");

export default async function (api) {
  if (process.env.FAKE_SERVICES !== "1") {
    api.note("unrecorded", "Needs a build started with FAKE_SERVICES=1 (contracts/fake-env.txt); run with FAKE_SERVICES=1.");
    return;
  }
  const stamp = Date.now();
  const missing = "contract-missing";
  const longMissing = "contractmissingtoken0123456789";      // long enough to reach the token lookup
  const abm = (method, path, body, expect) => api.call(method, `/api/abm${path}`, { ...(body === undefined ? {} : { body }), ...(expect ? { expect } : {}) });

  // ---- setup: an ABM account, a published hosted page on the seeded site -------------------------------------------
  const domain = `acme-${stamp}.example.com`;
  const picked = await abm("POST", "/accounts", { picks: [{ domain, tier: 1 }] });
  const account = picked.json?.accounts?.find((a) => a.domain === domain)?.id;
  const page = (await abm("POST", "/lp/pages", { from: "template", template: "demo", name: `Acme Unrecorded ${stamp}` })).json.page;
  await abm("POST", `/lp/pages/${page.id}/publish`, { live: true });
  const slug = (await abm("GET", `/lp/pages/${page.id}`)).json?.page?.slug ?? page.slug;
  const draft = (await abm("POST", "/lp/pages", { from: "template", template: "demo", name: `Acme Unpublished ${stamp}` })).json.page;

  // ---- /lp-site/{host}/{*path}: the customer's site sends <path>/* here -------------------------------------------
  const site = `/lp-site/${SITE}`;
  await api.call("GET", `${site}/_lp/ping`, { expect: 200 });
  await api.call("GET", `${site}/sitemap.xml`, { expect: 200 });
  await api.call("GET", `${site}/${slug}`, { expect: 200 });
  await api.call("GET", `${site}/${slug}`, { query: { utm_source: "contract", utm_campaign: "unrecorded" }, expect: 200 });
  await api.call("POST", `${site}/${slug}`, { headers: FORM, body: form({ name: "Acme Site Visitor", email: `site-${stamp}@example.com`, company: "Acme Test" }), expect: 303 });
  await api.call("GET", `${site}/${slug}`, { query: { sent: 1 }, expect: 200 });
  await api.call("GET", `${site}/${draft.slug}`, { expect: 404 });                 // not live
  await api.call("GET", `${site}/${missing}`, { expect: 404 });
  await api.call("POST", `${site}/${missing}`, { headers: FORM, body: form({ email: "visitor@example.com" }), expect: 404 });
  await api.call("GET", `${site}/Bad_Slug!`, { expect: 404 });
  await api.call("GET", "/lp-site/not_a_host/anything", { expect: 404 });
  await api.call("GET", "/lp-site/other-site.example/_lp/ping", { expect: 404 });    // no path site for that host
  await api.call("GET", `/lp-site/other-site.example/${slug}`, { expect: 404 });
  await api.call("GET", `${site}/a/${missing}/base`, { expect: 404 });
  // A renamed page answers its old address with 301 to the new one.
  await abm("PATCH", `/lp/pages/${page.id}`, { slug: `${slug}-moved` });
  await api.call("GET", `${site}/${slug}`, { expect: [301, 200] });
  await api.call("GET", `${site}/${slug}-moved`, { expect: 200 });

  // ---- /lp-host/{*path}: a subdomain's request, rewritten by the proxy (x-lp-host names the host) ------------------
  const host = { "x-lp-host": SITE };
  await api.call("GET", `/lp-host/${slug}-moved`, { headers: host, expect: 200 });
  await api.call("POST", `/lp-host/${slug}-moved`, { headers: { ...host, ...FORM }, body: form({ name: "Acme Host Visitor", email: `host-${stamp}@example.com` }), expect: 303 });
  await api.call("GET", `/lp-host/${slug}`, { headers: host, expect: [301, 200] });
  await api.call("GET", "/lp-host/robots.txt", { headers: host, expect: 404 });        // a path site's robots.txt is theirs
  await api.call("GET", "/lp-host/sitemap.xml", { headers: host, expect: 404 });
  await api.call("GET", `/lp-host/${missing}`, { headers: host, expect: 404 });
  await api.call("POST", `/lp-host/${missing}`, { headers: { ...host, ...FORM }, body: form({ email: "visitor@example.com" }), expect: 404 });
  await api.call("GET", `/lp-host/${slug}-moved`, { headers: { "x-lp-host": "go.unknown-site.example" }, expect: 404 });
  await api.call("GET", "/lp-host", { headers: host, expect: 404 });
  await api.call("GET", `/lp-host/a/${missing}/base`, { headers: host, expect: 404 });

  // ---- /api/abm/lp/form: form fills forwarded by the edge Worker with the shared key ------------------------------
  const edge = (query, headers, body, expect) => api.call("POST", "/api/abm/lp/form", { query, headers: { ...FORM, ...headers }, body: form(body), expect });
  const good = { host: SITE, slug: `${slug}-moved` };
  await edge(good, { "x-lp-edge-key": EDGE_KEY }, { name: "Acme Edge Visitor", email: `edge-${stamp}@example.com`, company: "Acme Test" }, 200);
  await edge(good, {}, { email: "edge@example.com" }, 401);
  await edge(good, { "x-lp-edge-key": "wrong-key-xx" }, { email: "edge@example.com" }, 401);
  await edge(good, { "x-lp-edge-key": "edge-test-ke" }, { email: "edge@example.com" }, 401);
  await edge({ host: "go.unknown-site.example", slug: good.slug }, { "x-lp-edge-key": EDGE_KEY }, { email: "edge@example.com" }, 404);
  await edge({ host: SITE, slug: missing }, { "x-lp-edge-key": EDGE_KEY }, { email: "edge@example.com" }, 404);
  await edge({ host: SITE, slug: draft.slug }, { "x-lp-edge-key": EDGE_KEY }, { email: "edge@example.com" }, 404);
  await edge({ host: SITE.toUpperCase(), slug: good.slug }, { "x-lp-edge-key": EDGE_KEY }, { email: "" }, [200, 400]);

  // ---- /api/abm/lp/pages/{id}/crm before HubSpot is connected -----------------------------------------------------
  const flow = (await abm("GET", "/flow")).json;
  const doc = structuredClone(flow.doc);
  doc.accounts.push({ id: account, name: "Acme Test", domain, industry: "Software", employees: 100, place: "", owner: "", stage: "target", latest: "Synthetic contract account", history: [], next: { who: "marketing", text: "Review test account" }, people: [], others: [], research: { goal: "", goalFrom: "", help: [], sells: [], position: { now: "" }, howSell: [], doing: [], channels: [], ads: [], people: [] }, findings: [], checks: [], seenAt: new Date().toISOString(), notes: [], sales: [], crm: { id: "hs-company-1001", name: "Acme Test" } });
  await abm("PUT", "/flow", { doc, version: flow.version });
  const crm = `/lp/pages/${page.id}/crm`;
  await abm("POST", crm, {}, 400);
  await abm("POST", crm, { accountIds: [] }, 400);
  await abm("POST", crm, { accountIds: [missing] });                                  // no CRM match: skipped, nothing sent
  await abm("POST", crm, { accountIds: [account] }, 409);                             // HubSpot not connected
  await abm("POST", `/lp/pages/${missing}/crm`, { accountIds: [account] }, 404);
  await api.call("POST", `/api/abm${crm}`, { body: "{", expect: 400 });

  // ---- /api/connections/nango/webhook: HMAC of the raw body ---------------------------------------------------------
  const nango = (raw, sig, expect) => api.call("POST", "/api/connections/nango/webhook", { body: raw, headers: sig === null ? {} : { "x-nango-hmac-sha256": sig }, expect });
  const authEvt = JSON.stringify({ type: "auth", operation: "creation", success: true, providerConfigKey: "hubspot", connectionId: "conn-contract-hubspot", tags: { organization_id: WS }, endUser: { organizationId: WS } });
  await nango(authEvt, null, 401);
  await nango(authEvt, hmac("wrong-secret", authEvt), 401);
  await nango(authEvt, hmac(NANGO_SECRET, authEvt).slice(0, 63), 401);
  await nango("{not json", hmac(NANGO_SECRET, "{not json"), 400);
  const syncEvt = JSON.stringify({ type: "sync", connectionId: "conn-contract-hubspot", providerConfigKey: "hubspot" });
  await nango(syncEvt, hmac(NANGO_SECRET, syncEvt, "base64"), 204);                    // base64 signature, event we don't use
  const otherCo = JSON.stringify({ type: "auth", operation: "creation", success: true, providerConfigKey: "hubspot", connectionId: "conn-x", tags: { organization_id: "not-a-uuid" } });
  await nango(otherCo, hmac(NANGO_SECRET, otherCo), 204);
  await nango(authEvt, hmac(NANGO_SECRET, authEvt), 204);                              // HubSpot connected
  await api.call("GET", "/api/connections/crm", { expect: 200 });

  // ---- /api/abm/lp/pages/{id}/crm with HubSpot connected (the fake answers through Nango's proxy) -----------------
  await abm("POST", crm, { accountIds: [account, missing] });

  // ---- /api/outbound/hooks/sender/{token} ---------------------------------------------------------------------------
  const bookings = await api.call("GET", "/api/outbound/bookings", { expect: 200 });
  const senderHook = new URL(bookings.json.hook).pathname.replace("/hooks/booking/", "/hooks/sender/");
  const senderEvt = { event_type: "reply_received", timestamp: "2026-12-01T10:00:00.000Z", campaign_id: "c1a7e2d0-0000-4000-8000-000000000001", lead_email: `lead-${stamp}@example.com`, email_account: "maya@getfernway.com", step: 1, variant: 1 };
  await api.call("POST", senderHook, { body: senderEvt, expect: 200 });
  await api.call("POST", senderHook, { body: [senderEvt, { ...senderEvt, event_type: "email_bounced", lead_email: `bounce-${stamp}@example.com` }], expect: 200 });
  await api.call("POST", senderHook, { body: senderEvt, headers: { "x-gtm-secret": senderHook.split("/").pop() }, expect: 200 });
  await api.call("POST", senderHook, { body: senderEvt, headers: { "x-gtm-secret": "wrong-secret" }, expect: 401 });
  await api.call("POST", senderHook, { body: "not json", expect: 400 });
  await api.call("POST", senderHook, { body: "42", expect: 400 });
  await api.call("POST", `/api/outbound/hooks/sender/${longMissing}`, { body: senderEvt, expect: 404 });
  await api.call("POST", "/api/outbound/hooks/sender/short", { body: senderEvt, expect: 404 });

  // ---- /api/abm/providers/hook/{token}: a webhook visitor-ID product ------------------------------------------------
  await abm("POST", "/providers", { provider: "generic" });
  const providers = (await abm("GET", "/providers")).json.providers;
  const provHook = new URL(providers.find((p) => p.key === "generic").hookUrl).pathname;
  await api.call("POST", provHook, { body: { domain, url: "https://fernway.example/pricing", at: "2026-12-01T10:00:00Z", name: "Acme Test" }, expect: 200 });
  await api.call("POST", provHook, { body: { visits: [{ domain: `unknown-${stamp}.example`, url: "https://fernway.example/" }, { name: "no domain" }] }, expect: 200 });
  await api.call("POST", provHook, { body: [], expect: 200 });
  await api.call("POST", provHook, { body: "not json", expect: 400 });
  await api.call("POST", `/api/abm/providers/hook/${longMissing}`, { body: { domain }, expect: 401 });
  await api.call("POST", "/api/abm/providers/hook/short", { body: { domain }, expect: 401 });
  await abm("POST", "/providers", { provider: "generic", disconnect: true });
  await api.call("POST", provHook, { body: { domain }, expect: 401 });                // disconnected: the old link stops

  // ---- /api/abm/email-campaigns: the sending tools' campaigns (mock mode: made-up Instantly and Smartlead) ----------
  await abm("GET", "/email-campaigns");
  await api.call("POST", "/api/outbound/sender", { body: { api_key: "" }, expect: 200 });
  await abm("GET", "/email-campaigns");
  await api.call("POST", "/api/outbound/sender", { body: { app: "smartlead", api_key: "sl-test-key" }, expect: 200 });
  await abm("GET", "/email-campaigns");
  await api.call("POST", "/api/outbound/sender", { body: { action: "disconnect", app: "smartlead" }, expect: 200 });
  await api.call("POST", "/api/outbound/sender", { body: { action: "disconnect", app: "instantly" }, expect: 200 });
  await abm("GET", "/email-campaigns");

  // ---- LinkedIn routes: only what never reaches LinkedIn (Node's address is fixed: nothing to fake) ----------------
  await abm("GET", "/linkedin/typeahead", undefined, 400);
  await abm("GET", "/linkedin/typeahead?facet=skills&q=Acme", undefined, 400);
  await abm("GET", "/linkedin/typeahead?facet=employers&q=A");                         // under 2 letters: [] without a call
  await abm("GET", "/linkedin/typeahead?facet=titles&q=%20%20");
  await abm("GET", "/linkedin/typeahead?facet=employers&q=Acme", undefined, 409);      // not connected
  await abm("POST", "/linkedin/sync", {});                                             // nothing launched: zeros
  await api.call("POST", "/api/abm/linkedin/sync", { body: "{", expect: 400 });
  const camp = (await abm("POST", "/linkedin/campaigns", { tier: 1, name: `Acme Unrecorded ${stamp}`, accountIds: [account] })).json;
  const cid = camp.id ?? camp.campaign?.id;
  await abm("POST", `/linkedin/campaigns/${cid}/launch`, {}, 409);                     // not created on LinkedIn yet
  await abm("POST", `/linkedin/campaigns/${missing}/launch`, {}, 404);
  await api.call("POST", `/api/abm/linkedin/campaigns/${cid}/launch`, { body: "{", expect: 400 });
  const image = `/api/abm/linkedin/campaigns/${cid}/image`;
  await api.call("POST", image, { form: { note: "no file" }, expect: 400 });
  await api.call("POST", image, { form: { file: "just text" }, expect: 400 });
  await api.call("POST", image, { form: { file: new Blob(["plain text"], { type: "text/plain" }) }, expect: 400 });
  await api.call("POST", image, { form: { file: new Blob([PNG], { type: "image/png" }) }, expect: 409 });   // no Company Page
  await api.call("POST", `/api/abm/linkedin/campaigns/${missing}/image`, { form: { file: new Blob([PNG], { type: "image/png" }) }, expect: 404 });
  await api.call("POST", image, { body: "not a form", headers: { "content-type": "text/plain" }, expect: [400, 503] });
  const flowLi = (body, expect) => api.call("POST", `/api/abm/flow/campaigns/${missing}/linkedin`, { body, expect });
  await flowLi({}, 400);
  await flowLi({ action: "launch" }, 400);
  await flowLi("{", 400);
  for (const action of ["draft", "start", "pause", "resume", "companies"]) await flowLi({ action }, 409);   // not connected

  // ---- /api/abm/oneads/{id}/picture: mock mode makes a stand-in picture, nothing leaves the machine ------------------
  const master = (await abm("POST", "/oneads", { name: `Acme Unrecorded creative ${stamp}` })).json.master;
  const pic = `/oneads/${master.id}/picture`;
  await abm("POST", pic, {}, 400);                                                      // no picture described
  await abm("PUT", `/oneads/${master.id}`, { brief: { picture: "A calm desk with a laptop and a stack of contracts, soft daylight" }, pay: "fal" });
  await abm("POST", pic, {}, 400);                                                      // own fal key missing
  await abm("PUT", `/oneads/${master.id}`, { pay: "credits" });
  await abm("POST", pic, {});
  await abm("POST", `/oneads/${missing}/picture`, {}, 404);
  await api.call("POST", `/api/abm${pic}`, { body: "{", expect: 400 });
  await sleep(1500);
  await abm("GET", `/oneads/${master.id}`);

  // ---- /api/abm/hooks/mail/{app}/{token}: delivery webhooks (unsigned + body-only signatures first) --------------
  const hooks = (await api.call("GET", "/api/abm/mail", { query: { hooks: 1 }, expect: 200 })).json.hooks;
  const mailHook = (app) => new URL(hooks[app]).pathname;
  const token = mailHook("thanks").split("/").pop();
  const thanksEvt = JSON.stringify({ event_type: "order_item.delivered", data: { "order.id": 4242, "order.metadata": { abm_mail: "mail-missing" }, "order_item.current_status": "delivered" } });
  await api.call("POST", mailHook("thanks"), { body: thanksEvt, expect: 200 });
  await api.call("POST", mailHook("thanks"), { body: "not json", expect: 400 });
  await api.call("POST", mailHook("thanks"), { body: JSON.stringify({ event_type: "something.else" }), expect: 200 });
  await api.call("POST", `/api/abm/hooks/mail/fedex/${token}`, { body: thanksEvt, expect: 404 });
  await api.call("POST", `/api/abm/hooks/mail/thanks/${longMissing}`, { body: thanksEvt, expect: 404 });
  await api.call("POST", "/api/abm/hooks/mail/thanks/short", { body: thanksEvt, expect: 404 });
  // PostGrid without a saved secret: a JWT body is refused, plain JSON is read.
  await api.call("POST", mailHook("postgrid"), { body: "eyJhbGciOiJIUzI1NiJ9.eyJ0eXBlIjoicG9zdGNhcmQudXBkYXRlZCJ9.c2ln", expect: 401 });
  await api.call("POST", mailHook("postgrid"), { body: JSON.stringify({ type: "postcard.updated", data: { id: "postcard_x", status: "completed" } }), expect: 200 });
  // Snappy: hex HMAC of the raw body.
  await api.call("POST", "/api/abm/mail", { body: { app: "snappy", webhook_secret: "snappy-test-secret" }, expect: 200 });
  const snappyEvt = JSON.stringify({ webhookData: { eventType: "gift-status-changed" }, eventData: { giftId: "gift-missing", status: "opened" } });
  await api.call("POST", mailHook("snappy"), { body: snappyEvt, headers: { "x-snappy-signature": hmac("snappy-test-secret", snappyEvt) }, expect: 200 });
  await api.call("POST", mailHook("snappy"), { body: snappyEvt, headers: { "x-snappy-signature": hmac("wrong-secret", snappyEvt) }, expect: 401 });
  await api.call("POST", mailHook("snappy"), { body: snappyEvt, expect: 401 });
  await api.call("POST", mailHook("snappy"), { body: "not json", headers: { "x-snappy-signature": hmac("snappy-test-secret", "not json") }, expect: 400 });
  // PostGrid with a secret: the body is an HS256 JWT signed with it.
  await api.call("POST", "/api/abm/mail", { body: { app: "postgrid", webhook_secret: "postgrid-test-secret" }, expect: 200 });
  const b64 = (o) => Buffer.from(JSON.stringify(o)).toString("base64url");
  const jwtHead = b64({ alg: "HS256", typ: "JWT" }), jwtBody = b64({ type: "postcard.updated", data: { id: "postcard_missing", status: "completed" } });
  const jwt = `${jwtHead}.${jwtBody}.${hmac("postgrid-test-secret", `${jwtHead}.${jwtBody}`, "base64url")}`;
  await api.call("POST", mailHook("postgrid"), { body: jwt, headers: { "content-type": "text/plain" }, expect: 200 });
  await api.call("POST", mailHook("postgrid"), { body: JSON.stringify({ payload: jwt }), expect: 200 });
  await api.call("POST", mailHook("postgrid"), { body: `${jwtHead}.${jwtBody}.${hmac("wrong", `${jwtHead}.${jwtBody}`, "base64url")}`, headers: { "content-type": "text/plain" }, expect: 401 });
  await api.call("POST", "/api/abm/mail", { body: { app: "postgrid", webhook_secret: "" }, expect: 200 });

  // ---- /api/pr/requests/{id}/send refusals that need no request ----------------------------------------------------
  await api.call("POST", `/api/pr/requests/${missing}/send`, { body: {}, expect: 404 });
  await api.call("POST", `/api/pr/requests/${missing}/send`, { body: "{", expect: 400 });

  // ---- the press desk: settings, the desk (the fake mail service), then signed inbound mail -------------------------
  await api.call("POST", "/api/pr/settings", { body: { spokesperson: { name: "Acme Test", title: "Founder", email: "press@example.com", bio: "A made-up spokesperson for synthetic contract tests." }, topics: ["contract management"], dailyCap: 5, pitchCap: 10, followUpDays: 4, minFit: 1, category: "contract management" }, expect: 200 });
  await api.call("POST", "/api/pr/desk", { body: {}, expect: 200 });
  await api.call("GET", "/api/pr/desk", { expect: 200 });

  // Time-bound signatures from here on: replay right after recording.
  const ts = String(Math.floor(Date.now() / 1000));
  const om = (raw, t, sig, expect) => api.call("POST", "/api/pr/inbox/webhook", { body: raw, headers: { ...(t === null ? {} : { "x-timestamp": t }), ...(sig === null ? {} : { "x-signature": sig }) }, expect });
  const signed = (raw, expect, t = ts) => om(raw, t, hmac(OPENMAIL_SECRET, `${t}.${raw}`), expect);
  const digest = [
    "Today's Queries:", "", "****************************", "INDEX", "****************************", "Business and Finance",
    " 1) Summary: Founders who replaced spreadsheets with contract software (Contract Weekly)", "****************************", "",
    "1) Summary: Founders who replaced spreadsheets with contract software", "Name: Dana Whitfield Contract Weekly", "Category: Business and Finance",
    `Email: query-${stamp}@helpareporter.net`, "Media Outlet: Contract Weekly", "Deadline: 5:00 PM EST - 30 December",
    "Query:", "I'm writing about how growing B2B companies move contract management out of spreadsheets and shared drives.",
    "Looking for founders or heads of legal ops who made the switch and can share what changed.", "Requirements:",
    "Must be a founder, COO or head of legal operations at a B2B company.", "", "Back to Top Back to Category Index", "-----------------------------------",
  ].join("\n");
  const inbound = JSON.stringify({ event: "message.received", inbox_id: INBOX, message: { id: `om-in-${stamp}`, from: "HARO <haro@helpareporter.com>", subject: "[HARO] Contract test edition", body_text: digest, received_at: new Date().toISOString() } });
  await om(inbound, null, null, 401);
  await om(inbound, ts, null, 401);
  await om(inbound, ts, hmac("wrong-secret", `${ts}.${inbound}`), 401);
  await om(inbound, ts, "zz-not-hex", 401);
  await signed(inbound, 401, String(Number(ts) - 600));                                   // stale
  await signed("{not json", 400);
  await signed(JSON.stringify({ event: "message.sent", inbox_id: INBOX }), 204);         // an event we don't use
  await signed(JSON.stringify({ event: "message.received", inbox_id: "inb_other", message: { id: `om-other-${stamp}`, from: "HARO <haro@helpareporter.com>", subject: "x", body_text: "x" } }), 204);
  await om(inbound, ts, `sha256=${hmac(OPENMAIL_SECRET, `${ts}.${inbound}`)}`, 204);    // stored; the scan runs on the worker
  await signed(inbound, 204);                                                             // the same message again: stored once
  const note = JSON.stringify({ event: "message.received", inbox_id: INBOX, message: { id: `om-note-${stamp}`, from: "Jane Reporter <jane@news.example>", subject: "Thanks", body_text: "Thanks for the note." } });
  await signed(note, 204);                                                                // not a digest: only matched to pitches

  // Wait for the scan (worker), then ask for a draft (the fake AI writes it) and wait again.
  const find = async () => {
    for (const view of ["fit", "hidden", "open"]) {
      const r = await api.call("GET", "/api/pr/requests", { query: { view }, expect: 200 });
      const hit = (r.json?.requests ?? []).find((x) => /spreadsheets/i.test(x.topic ?? ""));
      if (hit) return hit;
    }
    return null;
  };
  let req = null;
  for (let i = 0; i < 40 && !req; i++) { req = await find(); if (!req) await sleep(750); }
  if (!req) throw new Error("the press desk never turned the digest into a request");
  const send = `/api/pr/requests/${req.id}/send`;
  await api.call("POST", send, { body: {}, expect: 409 });                                // not drafted yet
  await api.call("POST", `/api/pr/requests/${req.id}/draft`, { body: {}, expect: 200 });
  let drafted = null;
  for (let i = 0; i < 40 && !drafted; i++) { const r = await find(); if (r?.status === "drafted") drafted = r; else await sleep(750); }
  if (!drafted) throw new Error("the draft never arrived");
  await api.call("POST", send, { body: { answer: "Happy to help. [add a customer result here]" }, expect: 422 });   // red check blocks it
  await api.call("POST", send, { body: "{", expect: 400 });
  await api.call("POST", send, { body: { answer: "We moved every contract out of spreadsheets last year. Renewals stopped slipping because each contract now has an owner and a reminder." }, expect: 200 });
  await api.call("POST", send, { body: {}, expect: 200 });                                // sent once: "already"
  await api.call("GET", "/api/pr/requests", { query: { view: "sent" }, expect: 200 });

  // ---- Lob and Goody signatures carry a timestamp (5 minutes) -------------------------------------------------------
  await api.call("POST", "/api/abm/mail", { body: { app: "lob", webhook_secret: "lob-test-secret" }, expect: 200 });
  const lobEvt = JSON.stringify({ event_type: { id: "postcard.delivered" }, body: { id: "psc_missing", metadata: { abm_mail: "mail-missing" } }, date_created: "2026-12-01T10:00:00.000Z" });
  const lts = String(Math.floor(Date.now() / 1000));
  await api.call("POST", mailHook("lob"), { body: lobEvt, headers: { "lob-signature-timestamp": lts, "lob-signature": hmac("lob-test-secret", `${lts}.${lobEvt}`) }, expect: 200 });
  await api.call("POST", mailHook("lob"), { body: lobEvt, headers: { "lob-signature-timestamp": String(Number(lts) - 600), "lob-signature": hmac("lob-test-secret", `${Number(lts) - 600}.${lobEvt}`) }, expect: 401 });
  await api.call("POST", mailHook("lob"), { body: lobEvt, headers: { "lob-signature-timestamp": lts, "lob-signature": "00" }, expect: 401 });
  const whsec = `whsec_${Buffer.from("goody-test-secret-bytes").toString("base64")}`;
  await api.call("POST", "/api/abm/mail", { body: { app: "goody", webhook_secret: "not-whsec" }, expect: 400 });
  await api.call("POST", "/api/abm/mail", { body: { app: "goody", webhook_secret: whsec }, expect: 200 });
  const goodyEvt = JSON.stringify({ event_type: "order.gift_opened", data: { id: "order_missing", order_batch_id: "batch_missing" } });
  const gts = String(Math.floor(Date.now() / 1000));
  const gsig = hmac(Buffer.from(whsec.slice(6), "base64"), `msg_contract.${gts}.${goodyEvt}`, "base64");
  await api.call("POST", mailHook("goody"), { body: goodyEvt, headers: { "svix-id": "msg_contract", "svix-timestamp": gts, "svix-signature": `v1,bogus v1,${gsig}` }, expect: 200 });
  await api.call("POST", mailHook("goody"), { body: goodyEvt, headers: { "svix-id": "msg_contract", "svix-timestamp": gts, "svix-signature": "v1,bogus" }, expect: 401 });
  await api.call("POST", "/api/abm/mail", { body: { app: "thanks", webhook_secret: "thanks-secret" }, expect: 400 });   // Thanks.io doesn't sign
  for (const app of ["lob", "goody", "snappy"]) await api.call("POST", "/api/abm/mail", { body: { app, webhook_secret: "" }, expect: 200 });
}
