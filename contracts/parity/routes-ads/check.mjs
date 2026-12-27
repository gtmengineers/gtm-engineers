// The Ads / Creatives routes (step 4; routes-ads): the LinkedIn ad library, the Meta view, Protect my brand
// name, creative sets, and the changed keyword plan (pages for ad groups, the check-then-create push), Make an ad,
// keys, files and the Meta upload from Creatives. Each row: [who, path, body, wait, method].
import { people, redirect, mask as baseMask, norm as baseNorm } from "../routes/common.mjs";
export { people, redirect };

export async function mask(id, sql) {
  const [{ plan }] = await sql(`select id::text as plan from ads_keyword_plans where company_id = $1`, [id]);
  return { ...(await baseMask(id, sql)), plan };
}
// Key order: the app answers a plan in its database's key order, Rust in its own field order; JSON readers don't
// care, so both are compared with keys sorted. Make an ad's job ids (8 letters) and a step's job (16) are fresh.
const sorted = (x) => Array.isArray(x) ? x.map(sorted)
  : x && typeof x === "object" ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, sorted(x[k])])) : x;
import { appendFileSync } from "node:fs";
const dump = (s) => { if (process.env.PARITY_DUMP) appendFileSync(process.env.PARITY_DUMP, s.slice(0, 1500) + "\n"); return s; };
export const norm = (s) => dump(JSON.stringify(sorted(JSON.parse(baseNorm(s)
  .replace(/"job":"[a-z0-9]{8}"/g, '"job":"<job>"')
  .replace(/"job":"[0-9a-f]{16}"/g, '"job":"<step>"')
  .replace(/"token":"[0-9a-f]{24}"/g, '"token":"<t>"')))));

const KP = "/api/ads/keyword-plan";
export const presses = (c) => {
  const id = c.mask.plan;
  const co = c.mask.co;
  return [
    // The ad library: one list for every workspace, members only.
    ["o", "/api/ads/library", undefined, null, "GET"],
    ["v", "/api/ads/library", undefined, null, "GET"],
    ["x", "/api/ads/library", undefined, null, "GET"],
    // Meta: not connected.
    ["o", "/api/ads/meta?range=7", undefined, null, "GET"],
    ["v", "/api/ads/meta", undefined, null, "GET"],
    ["x", "/api/ads/meta", undefined, null, "GET"],
    // Protect my brand name.
    ["o", "/api/ads/brand", undefined, null, "GET"],
    ["v", "/api/ads/brand", undefined, null, "GET"],
    ["x", "/api/ads/brand", undefined, null, "GET"],
    ["v", "/api/ads/brand", { action: "check" }],
    ["o", "/api/ads/brand", { action: "nope" }],
    ["o", "/api/ads/brand", "not json"],
    ["o", "/api/ads/brand", { action: "check" }],
    ["e", "/api/ads/brand", { action: "plan" }],
    // Creative sets.
    ["x", "/api/ads/set", { headline: "Sign faster" }],
    ["v", "/api/ads/set", { headline: "Sign faster" }],
    ["o", "/api/ads/set", "not json"],
    ["o", "/api/ads/set", "0"],
    ["o", "/api/ads/set", { headline: "   " }],
    ["o", "/api/ads/set", { headline: "Sign faster", sizes: ["nope"] }],
    ["o", "/api/ads/set", { headline: "Sign faster", sizes: ["li-1x1"], pay: "fal" }],
    ["o", "/api/ads/set", { headline: "Sign faster", sizes: ["meta-1x1", "meta-4x5", "meta-9x16", "li-1x1", "li-4x5", "li-1.91", "google-1.91", "google-4x5", "li-1x1"], angles: ["a", "b", "c", "d", "e", "f", "g"] }],
    ["e", "/api/ads/set", { headline: "Sign faster", brief: "Contract software for legal teams", sizes: ["li-1x1", "google-1.91", "li-1x1"], angles: ["Speed", "  "], cta: "Book a demo", brand: { name: "Actco", colors: ["#112233", "red"], fonts: { head: "Inter" } } }],
    // Make an ad from a picture in the ad library; files from the library.
    ["o", "/api/ads/make", { headline: "Sign faster", brief: "Like this one", size: "google-4x5", refKey: "adlib/acme/1.jpg", versions: 1 }],
    ["o", "/api/ads/file?key=adlib/acme/1.jpg", undefined, null, "GET"],
    ["o", "/api/ads/file?key=ads/someone-else/1.jpg", undefined, null, "GET"],
    // Keys: our own words, else the plain line.
    ["o", "/api/ads/keys", { provider: "fal", key: "x" }],
    ["o", "/api/ads/keys", { provider: "nope" }],
    // Google Ads not connected.
    ["o", "/api/ads/overview?range=7", undefined, null, "GET"],
    ["o", "/api/ads/campaign?id=123", undefined, null, "GET"],
    // Meta upload from Creatives: only an approved picture (no Meta connection here, so both refuse).
    ["o", "/api/ads/engine", { action: "upload", imageKey: `ads/${co}/draft.jpg`, link: "https://act.example" }],
    ["o", "/api/ads/engine", { action: "upload", imageKey: `ads/${co}/ok.jpg`, link: "https://act.example" }],
    // The keyword plan: pages for ad groups.
    ["o", KP, undefined, null, "GET"],
    ["v", KP, { id, action: "page_look", look: { template: "demo" } }],
    ["o", KP, { id, action: "page_look", look: { template: "nope" } }],
    ["o", KP, { id, action: "page_look", look: { template: "demo", drop: ["hero", "proof", 3], button: "  Get \n  pricing  ", headline: "promise" } }],
    ["o", KP, { id, action: "page_look", look: { template: "one", button: null } }],
    ["e", KP, { id, action: "approve_pages", groups: ["Contract software", "Nope"] }],
    ["o", KP, { id, action: "approve_pages", groups: ["Contract review"], on: false }],
    ["o", KP, { id, action: "approve_pages", groups: "Contract review" }],
    ["o", KP, { id, action: "publish_pages" }],
    ["o", KP, { id, action: "change_pages", instruction: "ok" }],
    ["o", KP, { id, action: "change_pages", instruction: "Make the button say Get pricing", groups: ["Contract review"] }],
    ["o", KP, { id: "00000000-0000-0000-0000-000000000000", action: "page_look", look: { template: "demo" } }],
    // The push: check first (Google Ads isn't connected here, so both refuse before any call).
    ["e", KP, { id, action: "push", account: "123", dailyBudget: 20 }],
    ["o", KP, { id, action: "push", account: "123", dailyBudget: 20, confirm: "abc" }],
    ["o", KP, { id, action: "push", account: "123", dailyBudget: 20, dryRun: true }],
    ["o", KP, { id, action: "refresh_pages" }],
  ];
};

export const tables = {
  plans: `select state, step, inputs, result - 'busy' as result, error, cost_usd::float as cost from ads_keyword_plans where company_id = '$C' order by created_at`,
  brand: `select key, doc from company_state where company_id = '$C' and key in ('ads_brand', 'gtm') order by key`,
  schedules: `select id, agent, name, job, frequency, weekday, time, enabled, price from agent_schedules where company_id = '$C' order by id`,
  audit: `select actor, via, tool, writes, ok, input from action_audit where workspace_id::text = '$C' order by id`,
  uploads: `select platform, kind, payload, status, via from ad_writes where company_id::text = '$C' order by created_at`,
};
