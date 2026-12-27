// apiAdapter (Phase B): the same types as the demo, answered by the endpoints -endpoint-list.md.
//   view   GET  /api/v/<id>?<params>&since=<version>     → Page<summary, row>, or { same, version } when unchanged
//   thing  GET  /api/t/<kind>/<id>                       → Page<summary, row>
//   list   GET  /api/l/<id>?cursor=&filter=&sort=&<params> → Page<summary, row> (PAGE rows)
//   action POST /api/a/<name>  body: request             → response
//   live   GET  /api/live (server-sent events: "these keys changed; version N")
// Which contracts it serves is set per endpoint in lib/data/index.ts (NEXT_PUBLIC_DATA_LIVE); the rest stay on demo.
// Views, item pages, lists and actions are wired; which ones go to the API is set per id (NEXT_PUBLIC_DATA_LIVE).
import type { ListQuery, Page, Params, Same } from "@/contracts/shape";
import type { Adapter, Key } from "./adapter";
import { changeBus } from "./adapter";
import type { ChatSignal } from "@/contracts/frame";
import { getLang, langHeaders } from "@/lib/i18n";

/** The contract ids served by the API (views, thing kinds, lists, actions): NEXT_PUBLIC_DATA_LIVE="search.competitors,…",
 *  or every one with NEXT_PUBLIC_DATA=api. */
export const LIVE_IDS = new Set((process.env.NEXT_PUBLIC_DATA_LIVE ?? "").split(",").map((x) => x.trim()).filter(Boolean));
export const ALL_LIVE = process.env.NEXT_PUBLIC_DATA === "api";
/** An id is live when it is listed, or its area is (`outbound.*`). */
export const isLive = (id: string) => ALL_LIVE || LIVE_IDS.has(id) || LIVE_IDS.has(`${id.split(".")[0]}.*`);

const bus = changeBus();

/** The last answer per request, so "anything new?" sends its version and keeps the copy when the server says "same". */
const last = new Map<string, Page<unknown, unknown>>();
const query = (p?: Params) => Object.entries(p ?? {}).filter(([, v]) => v !== undefined).sort(([a], [b]) => a.localeCompare(b)).map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(String(v))}`);

async function json<T>(url: string, init?: RequestInit): Promise<T> {
  const r = await fetch(url, { credentials: "same-origin", ...init, headers: { accept: "application/json", ...langHeaders(), ...(init?.body ? { "content-type": "application/json" } : {}) } });
  const body = (await r.json().catch(() => null)) as (T & { error?: string; signIn?: string }) | null;
  // Signed out (or the session ended): to the sign-in page, back here after.
  if (r.status === 401 && body?.signIn && typeof location !== "undefined") location.href = `${body.signIn}?next=${encodeURIComponent(location.pathname + location.search)}`;
  if (!r.ok || !body) throw new Error(body?.error ?? `Couldn't load (${r.status})`);
  return body;
}
const getJson = <T,>(url: string) => json<T>(url);

/** GET one endpoint, sending the version of the copy we have; "same" keeps that copy. */
async function cached(path: string, qs: string[], fresh = false): Promise<Page<unknown, unknown>> {
  // Per language: the server's text (summaries, card titles) comes back in the language asked for.
  const key = `${getLang()}:${path}?${qs.join("&")}`;
  const had = fresh ? undefined : last.get(key);
  const all = [...qs, ...(had ? [`since=${had.version}`] : [])].join("&");
  const out = await getJson<Page<unknown, unknown> | Same>(`${path}${all ? `?${all}` : ""}`);
  if ("same" in out) return had ?? cached(path, qs, true);
  last.set(key, out);
  return out;
}
const view = (id: string, params?: Params) => cached(`/api/v/${id}`, query(params));
const thing = (kind: string, id: string) => cached(`/api/t/${kind}/${encodeURIComponent(id)}`, []);
const list = (id: string, q?: ListQuery) => cached(`/api/l/${id}`, [...query(q?.params), ...query({ cursor: q?.cursor ?? undefined, filter: q?.filter, sort: q?.sort })]);

/* ------------------------------------------------------------------ the live channel (one per tab) */

/** Live chat signals (who's here, typing, @mentions) for whoever listens; the channel is the one every tab already has. */
const signalFns = new Set<(s: ChatSignal) => void>();
const openFns = new Set<() => void>();
/** Each time the live channel (re)connects: signals sent while it was down are lost, so say what needs saying again. */
export function onLiveOpen(fn: () => void): () => void { openFns.add(fn); return () => { openFns.delete(fn); }; }
export function onLiveSignal(fn: (s: ChatSignal) => void): () => void { signalFns.add(fn); hold(); return () => { signalFns.delete(fn); release(); }; }
let source: EventSource | null = null;
let listeners = 0;
function openLive() {
  if (source || typeof EventSource === "undefined") return;
  let opened = false;
  source = new EventSource("/api/live");
  source.addEventListener("signal", (e) => {
    try { const sig = JSON.parse((e as MessageEvent).data) as ChatSignal; for (const fn of signalFns) fn(sig); } catch { /* not ours */ }
  });
  source.addEventListener("changed", (e) => {
    try { for (const k of (JSON.parse((e as MessageEvent).data) as { keys: Key[] }).keys) bus.emit(k); } catch { /* not ours */ }
  });
  // After a dropped connection the browser reconnects by itself; signals sent meanwhile are lost, so each live view
  // checks once ("anything new?" is a version check, cheap when nothing changed).
  source.addEventListener("ready", () => { for (const fn of openFns) fn(); });
  source.addEventListener("ready", () => { if (opened) for (const id of LIVE_IDS) for (const k of ["view", "thing", "list"]) bus.emit(id.endsWith(".*") ? [k] : [k, id]); opened = true; });
}
function closeLive() { source?.close(); source = null; }
// Screens subscribe and unsubscribe as they re-render; closing the channel the moment the count touches 0 and opening it
// again loses the signals sent in between (a "typing", a "here"). It closes only after a few seconds with nobody on it.
let closing: ReturnType<typeof setTimeout> | null = null;
function hold() { if (closing) { clearTimeout(closing); closing = null; } if (listeners++ === 0 || !source) openLive(); }
function release() { if (--listeners === 0) closing = setTimeout(() => { closing = null; if (listeners === 0) closeLive(); }, 5000); /* local-only: closes an idle connection, no request */ }

export const apiAdapter: Adapter = {
  name: "api",
  view: (id, params) => view(id, params) as never,
  thing: (kind, id) => thing(kind, id) as never,
  list: (id, q) => list(id, q) as never,
  async act(name, req) {
    const out = await json<unknown>(`/api/a/${name}`, { method: "POST", body: JSON.stringify(req ?? {}) });
    // Another company: the live channel follows the session's company, and every cached view belonged to the old one.
    if (name === "frame.switchCompany") { last.clear(); if (source) { closeLive(); openLive(); } bus.emit([]); }
    return out as never;
  },
  subscribe(fn) {
    const off = bus.subscribe(fn);
    hold();
    return () => { off(); release(); };
  },
};
