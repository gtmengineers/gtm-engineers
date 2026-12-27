// Follows the website read from onboarding: starts it on our server, polls its steps, and fills in the
// workspace (context, competitors), the brand and the Brain as each part lands. If our server can't be reached it falls
// back to the in-browser demo read, so onboarding never gets stuck.
import { act } from "./store";
import { gtm } from "./gtm";
import { siteMemories } from "./brain";
import type { SiteChange, SiteJob } from "./site-read";

let following = "";
// Demo stand-in for an address that can't be reached: the honest failure state, never the sample company's brand.
const UNREADABLE = /fail|unreachable|broken|offline|doesnotexist|does-not-exist|invalid/i;

/** A stable id for this browser's workspace until there are real accounts, so limits and the ledger count per workspace. */
export function workspaceId(): string {
  try { let id = localStorage.getItem("gtm-ws-id"); if (!id) { id = `ws_${Math.random().toString(36).slice(2, 12)}`; localStorage.setItem("gtm-ws-id", id); } return id; } catch { return "ws_anon"; }
}

export async function followSiteRead(url: string, workspace = workspaceId()) {
  const mine = `${url}:${Date.now()}`; following = mine;
  gtm.siteBrandPending();
  let id: string;
  try {
    const r = await fetch("/api/site/read", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ url, workspace }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) {
      // A bad address or the limit: show the reason and let them fill the fields in themselves.
      act.applySiteRead({ id: "", domain: url, status: "failed", steps: [], result: { domain: url }, error: String(j.error ?? "We couldn't read that site.") });
      gtm.brandFromSite({ site: url });
      return;
    }
    id = j.id;
  } catch { act.siteReadOffline(url); gtm.brandFromSite({ site: url, demo: !UNREADABLE.test(url) }); return; }

  let brandDone = false;
  for (let i = 0; i < 400 && following === mine; i++) {
    await new Promise((r) => setTimeout(r, i < 10 ? 350 : 800));
    let job: SiteJob;
    try { const r = await fetch(`/api/site/read?id=${encodeURIComponent(id)}`, { cache: "no-store" }); if (!r.ok) continue; job = await r.json(); } catch { continue; }
    act.applySiteRead(job);
    const brandStep = job.steps.find((s) => s.key === "brand")?.state;
    if (!brandDone && (brandStep === "done" || brandStep === "failed" || job.status !== "running")) {
      brandDone = true;
      gtm.brandFromSite({ site: job.domain, name: job.result.company, logoUrl: job.result.logoUrl, logoDarkUrl: job.result.logoDarkUrl, colors: job.result.colors, fonts: job.result.fonts, fontsFrom: job.result.fontsFrom, tone: job.result.tone, demo: job.result.demo });
    }
    if (job.status !== "running") {
      if (job.status === "done" && !job.result.demo) act.brainFromSite(siteMemories(job.result));
      // Products with their own pages and pictures; the demo read keeps the stand-in products.
      if (job.status === "done" && !job.result.demo) gtm.productsFromSite(job.result.offerings ?? [], job.domain);
      return;
    }
  }
}

/** The main market changed on "What we found": set it, then look up competitors in that country only. */
export async function changeMarket(domain: string, country: string, language?: string) {
  act.setMarket(country, language);
  try {
    const r = await fetch("/api/site/read", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ url: domain, workspace: workspaceId(), market: country, only: "competitors" }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok || !j.id) return;
    for (let i = 0; i < 120; i++) {
      await new Promise((res) => setTimeout(res, 500));
      const g = await fetch(`/api/site/read?id=${encodeURIComponent(j.id)}`, { cache: "no-store" }).then((x) => (x.ok ? x.json() : null)).catch(() => null) as SiteJob | null;
      if (g && g.status !== "running") { if (g.status === "done") act.setSiteCompetitors(g.result.competitors ?? []); return; }
    }
  } catch { /* keep the current list */ }
}

/** "Re-read now" on Company › Brand: re-read the site and apply what changed. Returns the change, or null if nothing did. */
export async function rereadSite(domain: string): Promise<{ change: SiteChange | null; error?: string }> {
  try {
    const r = await fetch("/api/site/reread", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ workspace: workspaceId(), domain }) });
    const j = await r.json().catch(() => ({}));
    if (!r.ok) return { change: null, error: String(j.error ?? "Couldn't re-read the site.") };
    if (j.change) { act.applySiteChange(j.change); void markChangesSeen([j.change.id]); }
    return { change: j.change ?? null };
  } catch { return { change: null, error: "Couldn't reach the server." }; }
}

/** Fonts and light/dark logos from the home page, into the brand. Free. */
export async function readBrandStyle(domain: string): Promise<void> {
  try {
    const r = await fetch(`/api/site/style?domain=${encodeURIComponent(domain)}`, { cache: "no-store" });
    if (!r.ok) return;
    const j = await r.json().catch(() => ({}));
    gtm.brandStyleFromSite(j.style ?? null);
  } catch { /* offline: try again next visit */ }
}

/** Changes the weekly re-read found while you were away: into the Brain and Home, then marked seen on the server. */
export async function pullSiteChanges() {
  try {
    const r = await fetch(`/api/site/changes?workspace=${encodeURIComponent(workspaceId())}`, { cache: "no-store" });
    const j = await r.json().catch(() => ({ changes: [] }));
    const list: SiteChange[] = Array.isArray(j.changes) ? j.changes : [];
    for (const c of [...list].reverse()) act.applySiteChange(c);
    if (list.length) void markChangesSeen(list.map((c) => c.id));
  } catch { /* offline: nothing to pull */ }
}
function markChangesSeen(ids: string[]) {
  return fetch("/api/site/changes", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ workspace: workspaceId(), ids }) }).catch(() => {});
}
