// Audience versions on Cloudflare's edge. The app compiles one HTML file per version (plus a held-out copy of the
// base for each version, so the beacon and form count the holdout against the right version) and this small routing
// map; the gtm-pages Worker (cloudflare/pages) reads the map and picks the file. No database, no app.
//
// Same answer as lib/lp-versions.ts resolve() for an anonymous visitor (no company link): ?v=<id> forces a ready
// version, else the first ready version whose audience matches what the request says (utm_source, utm_campaign,
// country; facts the edge can't know, like industry, never match there), else the base. Holdout: fnv1a(lpvid cookie :
// page id) % 100 < holdout keeps a matched visitor on the base (sticky; the Worker sets the cookie on the first
// matched visit). Self-contained on purpose (the Worker bundles it): no imports.

export type EdgeCond = { field: string; values?: string[]; min?: number; max?: number };
export type EdgeAudience = { match: "all" | "any"; rules: (EdgeCond | EdgeAudience)[] };
export type EdgeRoutes = {
  v: 1; pageId: string; stamp: string; holdout: number;
  /** Ready versions in priority order: their file and the held-out base file (both names without ".html"). */
  versions: { id: string; file: string; held: string; audience: EdgeAudience }[];
  /** A path site's prefix ("/resources"): forms and redirects answer on the customer's address. */
  prefix?: string;
};
/** An earlier address of a page (its slug changed after publish): the Worker answers 301 to `to` (+ the same query). */
export type EdgeMoved = { v: 1; moved: string };
export const isMoved = (r: unknown): r is EdgeMoved => !!r && typeof (r as EdgeMoved).moved === "string" && /^\/[a-z0-9/-]{1,200}$/.test((r as EdgeMoved).moved);
export type EdgeVisit = { v?: string | null; utmSource?: string | null; utmCampaign?: string | null; country?: string | null; cookieId?: string | null };
export type EdgePick = { file: string; versionId: string; holdout: boolean; wouldBe?: string;
  /** The answer depends on the lpvid cookie (a version matched and the holdout is on): send it private, set the cookie if new. */
  usesCookie: boolean };

export function fnvBucket(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193); }
  return (h >>> 0) % 100;
}
const norm = (s: unknown) => String(s ?? "").trim().toLowerCase();
const ALIAS: Record<string, string> = { us: "united states", usa: "united states", uk: "united kingdom", gb: "united kingdom", in: "india", de: "germany", fr: "france", ca: "canada", au: "australia", sg: "singapore", nl: "netherlands", ie: "ireland" };
const country = (s: unknown) => { const n = norm(s); return ALIAS[n] ?? n; };
const isAud = (r: EdgeCond | EdgeAudience): r is EdgeAudience => Array.isArray((r as EdgeAudience).rules);
function hit(c: EdgeCond, f: EdgeVisit): boolean {
  const vals = (c.values ?? []).map((x) => norm(x)).filter(Boolean);
  if (c.field === "utm_source") return !!f.utmSource && vals.includes(norm(f.utmSource));
  if (c.field === "utm_campaign") return !!f.utmCampaign && vals.includes(norm(f.utmCampaign));
  if (c.field === "country") { const k = country(f.country); return !!k && vals.map(country).includes(k); }
  return false;   // industry, size, title, list, tier, stage: account facts the edge doesn't have
}
export function edgeMatch(a: EdgeAudience, f: EdgeVisit): boolean {
  if (!a.rules?.length) return false;
  const hits = a.rules.map((r) => (isAud(r) ? edgeMatch(r, f) : hit(r, f)));
  return a.match === "any" ? hits.some(Boolean) : hits.every(Boolean);
}
/** Which file a request gets. */
export function pickEdge(r: EdgeRoutes, f: EdgeVisit): EdgePick {
  const forced = f.v ? r.versions.find((x) => x.id === f.v) : undefined;
  const m = forced ?? r.versions.find((x) => edgeMatch(x.audience, f));
  if (!m) return { file: "default", versionId: "base", holdout: false, usesCookie: false };
  const usesCookie = r.holdout > 0;
  if (usesCookie && f.cookieId && fnvBucket(`${f.cookieId}:${r.pageId}`) < r.holdout) return { file: m.held, versionId: "base", holdout: true, wouldBe: m.id, usesCookie };
  return { file: m.file, versionId: m.id, holdout: false, usesCookie };
}
/** Does any version use the visitor's country (then even base answers can't sit in a shared cache)? */
export const usesCountry = (r: EdgeRoutes) => JSON.stringify(r.versions.map((v) => v.audience)).includes('"country"');
