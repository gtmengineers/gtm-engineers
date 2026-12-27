// @demo-data — Search's demo "server": answers contracts/search.ts from the demo records (search-data.ts) through the
// same builders the live server uses (lib/views/search.ts), and owns their state (tracked keywords, plan).
import { SEARCH_PROFILE } from "@/components/agent-search/profile-data";
import type { LiveRes } from "@/contracts/search";
import type { TableSummary } from "@/contracts/shape";
import { buildSearch } from "@/lib/views/search";
import { fixtureSearchData } from "./search-data";
import { changed, page, pageOf, registerDemo } from "./registry";
import { isLive } from "@/lib/mode";

const data = fixtureSearchData();
const b = buildSearch(data, page, pageOf);

/* ------------------------------------------------------------------ live calls (Search on a real workspace) */

// The same requests the screens used to make, answered with status and body; a failed connection rejects.
async function http(url: string, init?: RequestInit): Promise<LiveRes> {
  const r = await fetch(url, { cache: "no-store", ...init });
  let body: LiveRes["body"] = null; try { body = await r.json(); } catch { body = null; }
  return { ok: r.ok, status: r.status, body };
}
const post = (url: string, json?: unknown, method = "POST"): Promise<LiveRes> => http(url, { method, ...(json === undefined ? {} : { headers: { "content-type": "application/json" }, body: JSON.stringify(json) }) });

registerDemo({
  views: { ...b.views, "search.profile": () => page({ profile: SEARCH_PROFILE }) },
  things: b.things,
  lists: b.lists,
  actions: {
    "search.readCompetitors": () => ({ reading: data.competitors.filter((c) => c.watch).length, readyIn: "about 2 minutes" }),
    "search.write": ({ id, step }) => {
      const p = data.plan.find((x) => x.id === id);
      if (!p) throw new Error("No such page in the plan");
      p.stage = { plan: "Planned", write: "Your turn", approve: "Approved", publish: "Published" }[step];
      changed(["view", "search.plan"]);
      return { ok: true, stage: p.stage };
    },
    "search.run": ({ job }) => ({ ok: true, jobId: `demo-${job}` }),
    "search.track": ({ keywords, country = "United States" }) => {
      const fresh = [...new Set(keywords.map((k) => k.trim()).filter(Boolean))].filter((k) => !b.isTracked(k));
      data.tracked = [...fresh.map((kw) => ({ kw, change: 0, sv: data.kwResearch.find((r) => r.keyword === kw)?.sv ?? 0, serp: "Checked on Monday", country, spark: "", pos: undefined, best: undefined, page: undefined })), ...data.tracked];
      if (fresh.length) changed(["view", "search.rankings"], ["list", "search.tracked"]);
      return { added: fresh.length };
    },
    "search.untrack": ({ keywords }) => {
      const gone = new Set(keywords.map((k) => k.trim().toLowerCase())); const before = data.tracked.length;
      data.tracked = data.tracked.filter((x) => !gone.has(x.kw.toLowerCase()));
      changed(["view", "search.rankings"], ["list", "search.tracked"]);
      return { removed: before - data.tracked.length };
    },
    "search.removePrompts": ({ prompts }) => {
      const gone = new Set(prompts.map((k) => k.trim().toLowerCase())); const before = data.prompts.length;
      data.prompts = data.prompts.filter((x) => !gone.has(x.p.toLowerCase()));
      changed(["list", "search.prompts"]);
      return { removed: before - data.prompts.length };
    },
    "search.addPrompts": ({ prompts }) => {
      const fresh = [...new Set(prompts.map((k) => k.trim()).filter(Boolean))].filter((p) => !data.prompts.some((x) => x.p.toLowerCase() === p.toLowerCase()));
      data.prompts = [...fresh.map((p, i) => ({ id: `pn${Date.now()}${i}`, p, topic: "", chatgpt: "Checked on Monday", gemini: "Checked on Monday", overview: "Checked on Monday", vol: "" })), ...data.prompts];
      if (fresh.length) changed(["list", "search.prompts"]);
      return { added: fresh.length };
    },
    "search.live.wallet": () => http("/api/wallet/topup"),
    "search.live.topup": ({ amount }) => post("/api/wallet/topup", { action: "add", amount }),
    "search.live.ask": ({ message }) => post("/api/search/ask", { message }),
    "search.live.askThread": () => http("/api/search/ask"),
    "search.live.trackCompetitor": ({ identify }) => post("/api/competitors/track", { identify, step: "all" }),
    "search.live.performance": ({ domain }) => http(`/api/search/performance?domain=${encodeURIComponent(domain)}&range=28d`),
    "search.live.planImport": ({ form, link, text }) => (form ? http("/api/search/plan-import", { method: "POST", body: form }) : post("/api/search/plan-import", { link, text })),
    "search.live.promptSuggest": () => http("/api/search/suggest?for=prompts"),
    "search.live.aiVisibility": () => http("/api/search/ai-visibility"),
    "search.live.aiVisibilityRun": () => post("/api/search/ai-visibility"),
    "search.live.wordpress": () => http("/api/search/wordpress"),
    "search.live.wordpressSave": (req) => post("/api/search/wordpress", req),
    "search.live.wordpressRemove": () => post("/api/search/wordpress", undefined, "DELETE"),
    "search.live.members": () => http("/api/access/members"),
    "search.live.creditsHistory": () => http("/api/credits/history"),
    "search.live.schedules": () => http("/api/schedules"),
    "search.live.scheduleSave": ({ key, body }) => post("/api/schedules", { key, ...body }),
    "search.live.setupIcps": ({ icps, offer }) => post("/api/outbound/icps", { action: "setup_icps", icps, offer }),
    "search.live.account": () => http("/api/account"),
    // Demo: no wallet server to ask (the real one answers in Phase B); same result as before when it failed.
    "search.live.creditsMe": () => (isLive() ? http("/api/credits/me") : ({ ok: false, status: 404, body: null } as never)),
    "search.live.activity": () => http("/api/activity?agent=search"),
    "search.live.competitors": () => http("/api/search/competitors"),
    ...b.tools,
  },
});

export type { TableSummary };

/* ------------------------------------------------------------------ the Search workspace (the old app's engine as the demo server) */
// Search's chat, setup, plan board, page review and publishing read one workspace: its pages, ideas, plan, drafts and
// publishing state. The demo serves it from the Search engine (lib/store), which runs here, on the data side: its
// 400 ms tick moves demo jobs along and each change signals "search.workspace changed", so the screens hold no
// timers and no polls. Actions run the engine's own steps by name. Phase B serves the same view and actions.
import { loadDemoData } from "@/lib/demo-lazy";
import { act as engineAct } from "@/lib/store/act";
import { engineTick } from "@/lib/store/engine";
import { store as engineStore } from "@/lib/store/state";
import { whenReady } from "./registry";
import { isLive as isLiveId } from "../api";

whenReady(loadDemoData().then(() => {
  // Live (Phase B): the engine runs on the server; this tab's copy is filled from its answers (workspace.tsx).
  if (isLiveId("search.workspace")) return;
  engineStore.load();
  engineStore.subscribe(() => changed(["view", "search.workspace"]));
  setInterval(engineTick, 400); // the demo server's job clock (not a screen timer; demo state in this tab, no requests) // local-only
}));

registerDemo({
  views: { "search.workspace": () => page(engineStore.get()) },
  actions: {
    "search.act": ({ name, args }) => {
      const fn = (engineAct as unknown as Record<string, (...a: unknown[]) => unknown>)[name];
      if (!fn) throw new Error(`search.act: no step called ${name}`);
      return { result: fn(...args) };
    },
  },
});
