"use client";
// /agent/dev-contracts: the page npm run check:contracts and the endpoint list read (E22). It loads
// every agent's registries and every demo area, calls each contract once through the demo adapter, and reports:
// responses that miss the shape or a listed summary field, lists over PAGE rows, responses over 100 KB, handlers
// without a contract and contracts without a handler, and registry entries (views, Library items, tools) that don't
// point at a contract. Not linked from anywhere.
import { useEffect, useState } from "react";
import "@/components/agent-search/app";
import "@/components/agent-abm/app";
import "@/components/agent-outbound/app";
import "@/app/agent/linkedin/_ui/spec";
import "@/app/agent/newsletter/_ui/spec";
import "@/app/agent/creatives/_ui/spec";
import "@/app/agent/pr/_ui/spec";
import "@/app/agent/ads/_ui/spec";
import "@/components/agent-frame/extras";
import { ALL_CONTRACTS, PAGE, type Params } from "@/contracts";
import { agentViews } from "@/components/agent-ui/kit/patterns/pins";
import { allSchedules, allTools, libraryItems } from "@/components/agent-ui/kit/patterns/registry";
import { demoAdapter, loadAllDemo } from "@/lib/data/demo";
import { apiAdapter, isLive } from "@/lib/data/api";

const AGENTS = ["chief", "search", "abm", "outbound", "linkedin", "newsletter", "creatives", "pr", "ads"];
type Endpoint = { area: string; kind: "view" | "thing" | "list" | "action"; id: string; method: string; path: string; summary: string[]; note?: string; price?: string; bytes?: number; rows?: number };
export type ContractsReport = { problems: string[]; live: string[]; endpoints: Endpoint[]; registry: { views: number; library: number; tools: number; schedules: number }; views: { agent: string; id: string; label: string; contract?: string }[] };

async function build(): Promise<ContractsReport> {
  const handlers = await loadAllDemo();
  const problems: string[] = [];
  const endpoints: Endpoint[] = [];
  const declared = { views: new Set<string>(), things: new Set<string>(), lists: new Set<string>(), actions: new Set<string>() };
  const shape = (where: string, r: unknown, fields: string[], list: boolean) => {
    const x = r as { version?: unknown; summary?: Record<string, unknown>; rows?: unknown; nextCursor?: unknown; updatedAt?: unknown };
    if (!x || typeof x !== "object") { problems.push(`${where}: no response`); return 0; }
    if (typeof x.version !== "number") problems.push(`${where}: version is not a number`);
    if (!x.summary || typeof x.summary !== "object") problems.push(`${where}: no summary`);
    else for (const f of fields) if (!(f in x.summary)) problems.push(`${where}: summary.${f} missing`);
    if (!Array.isArray(x.rows)) problems.push(`${where}: rows is not a list`);
    else if (list && x.rows.length > PAGE) problems.push(`${where}: ${x.rows.length} rows (lists answer at most ${PAGE} a page)`); // not-a-count: the check itself
    if (!(x.nextCursor === null || typeof x.nextCursor === "string")) problems.push(`${where}: nextCursor is not string|null`);
    if (typeof x.updatedAt !== "string") problems.push(`${where}: updatedAt is not a string`);
    let bytes = 0; try { bytes = JSON.stringify(r).length; } catch { problems.push(`${where}: not JSON (functions or cycles in the response)`); }
    if (bytes > 100_000) problems.push(`${where}: ${Math.round(bytes / 1024)} KB (budget 100 KB)`);
    return bytes;
  };
  for (const area of ALL_CONTRACTS) {
    for (const [id, c] of Object.entries(area.views ?? {})) {
      declared.views.add(id);
      const e: Endpoint = { area: area.area, kind: "view", id, method: "GET", path: `/api/v/${id}`, summary: c!.summary, note: c!.note };
      try { const r = await demoAdapter.view(id as never, (c!.sample ?? {}) as Params); e.bytes = shape(`view ${id}`, r, c!.summary, false); e.rows = (r as { rows: unknown[] }).rows?.length; } catch (err) { problems.push(`view ${id}: ${(err as Error).message}`); }
      endpoints.push(e);
    }
    for (const [id, c] of Object.entries(area.things ?? {})) {
      declared.things.add(id);
      const e: Endpoint = { area: area.area, kind: "thing", id, method: "GET", path: `/api/t/${id}/:id`, summary: c!.summary, note: c!.note };
      if (!c!.sample) problems.push(`thing ${id}: no sample id to check`);
      else try { const r = await demoAdapter.thing(id as never, c!.sample); e.bytes = shape(`thing ${id}/${c!.sample}`, r, c!.summary, false); } catch (err) { problems.push(`thing ${id}: ${(err as Error).message}`); }
      endpoints.push(e);
    }
    for (const [id, c] of Object.entries(area.lists ?? {})) {
      declared.lists.add(id);
      const e: Endpoint = { area: area.area, kind: "list", id, method: "GET", path: `/api/l/${id}?cursor&filter&sort`, summary: c!.summary, note: c!.note };
      try { const r = await demoAdapter.list(id as never, { params: (c!.sample ?? {}) as Params }); e.bytes = shape(`list ${id}`, r, c!.summary, true); e.rows = (r as { rows: unknown[] }).rows?.length; } catch (err) { problems.push(`list ${id}: ${(err as Error).message}`); }
      endpoints.push(e);
    }
    for (const [id, c] of Object.entries(area.actions ?? {})) {
      declared.actions.add(id);
      endpoints.push({ area: area.area, kind: "action", id, method: "POST", path: `/api/a/${id}`, summary: [], note: c!.note, price: c!.price });
    }
  }
  // Contracts served by the API (NEXT_PUBLIC_DATA_LIVE): the real answer has the same shape, the same summary fields
  // and the same row and table-cell keys as the demo's.
  const live: string[] = [];
  const keys = (o: unknown) => (o && typeof o === "object" ? Object.keys(o).sort().join(",") : "");
  type Resp = { summary: Record<string, unknown>; rows: unknown[] };
  const compare = (where: string, r: Resp, d: Resp, fields: string[], list: boolean) => {
    shape(where, r, fields, list);
    // Search's workspace is the engine's whole state, most of it optional (set as the work goes on): the live one has
    // every field the fresh demo one has, and may have more.
    const open = /search\.workspace/.test(where), dk = Object.keys(d.summary ?? {}), rk = Object.keys(r.summary ?? {});
    if (open ? dk.some((k) => !rk.includes(k)) : keys(r.summary) !== keys(d.summary)) problems.push(`${where}: summary fields ${keys(r.summary)} ≠ demo ${keys(d.summary)}`);
    // Rows: every field the live rows carry is one the demo rows have, and the fields every demo row has (the
    // required ones) are in every live row. Optional fields (note, readOnly…) may be missing on either side.
    if (r.rows.length && d.rows.length) { // not-a-count: the check itself
      // Fields set to undefined don't travel as JSON: only fields with a value count.
      const dk = d.rows.map((x) => Object.entries(x as object).filter(([, v]) => v !== undefined).map(([k]) => k));
      const any = new Set(dk.flat()), all = [...any].filter((k) => dk.every((ks) => ks.includes(k)));
      for (const row of r.rows) {
        const lk = Object.keys(row as object);
        const extra = lk.filter((k) => !any.has(k)), missing = all.filter((k) => !lk.includes(k));
        if (extra.length || missing.length) { problems.push(`${where}: row fields${extra.length ? ` not in the demo: ${extra.join(",")}` : ""}${missing.length ? ` missing: ${missing.join(",")}` : ""}`); break; }
      }
    }
    for (const [k, v] of Object.entries(d.summary)) {
      const lv = r.summary[k] as { columns?: { id: string }[] } | { cells?: unknown }[] | undefined;
      if (v && typeof v === "object" && "columns" in v) { const ids = (x: unknown) => ((x as { columns?: { id: string }[] })?.columns ?? []).map((col) => col.id).join(","); if (ids(lv) !== ids(v)) problems.push(`${where}: summary.${k} columns ${ids(lv)} ≠ demo ${ids(v)}`); }
      if (Array.isArray(v) && Array.isArray(lv) && v[0] && lv[0] && keys((v[0] as { cells?: unknown }).cells) !== keys((lv[0] as { cells?: unknown }).cells)) problems.push(`${where}: summary.${k} cells differ from demo`);
      // Item pages and detail views carry tables inside their summary: same columns as the demo's.
      if (v && typeof v === "object" && !Array.isArray(v) && !("columns" in v)) for (const [k2, v2] of Object.entries(v)) {
        const l2 = (lv as Record<string, unknown> | undefined)?.[k2] as { summary?: { columns?: { id: string }[] } } | undefined;
        const ids = (x?: { summary?: { columns?: { id: string }[] } }) => (x?.summary?.columns ?? []).map((col) => col.id).join(",");
        if (v2 && typeof v2 === "object" && "summary" in (v2 as object) && ids(l2) !== ids(v2 as never)) problems.push(`${where}: summary.${k}.${k2} columns ${ids(l2)} ≠ demo ${ids(v2 as never)}`);
      }
    }
  };
  for (const area of ALL_CONTRACTS) {
    for (const [id, c] of Object.entries(area.views ?? {})) {
      if (!isLive(id)) continue;
      live.push(id);
      try { const params = (c!.sample ?? {}) as Params; const [r, d] = await Promise.all([apiAdapter.view(id as never, params), demoAdapter.view(id as never, params)]) as unknown as [Resp, Resp]; compare(`live view ${id}`, r, d, c!.summary, false); }
      catch (err) { problems.push(`live view ${id}: ${(err as Error).message}`); }
    }
    for (const [id, c] of Object.entries(area.things ?? {})) {
      if (!isLive(id) || !c!.sample) continue;
      live.push(id);
      try { const [r, d] = await Promise.all([apiAdapter.thing(id as never, c!.sample), demoAdapter.thing(id as never, c!.sample)]) as unknown as [Resp, Resp]; compare(`live thing ${id}/${c!.sample}`, r, d, c!.summary, false); }
      catch (err) { problems.push(`live thing ${id}: ${(err as Error).message}`); }
    }
    for (const [id, c] of Object.entries(area.lists ?? {})) {
      if (!isLive(id)) continue;
      live.push(id);
      try { const q = { params: (c!.sample ?? {}) as Params }; const [r, d] = await Promise.all([apiAdapter.list(id as never, q), demoAdapter.list(id as never, q)]) as unknown as [Resp, Resp]; compare(`live list ${id}`, r, d, c!.summary, true); }
      catch (err) { problems.push(`live list ${id}: ${(err as Error).message}`); }
    }
  }
  // Handlers and contracts match one to one.
  for (const [kind, map] of Object.entries(handlers) as [keyof typeof declared, Map<string, unknown>][]) {
    for (const id of map.keys()) if (!declared[kind].has(id)) problems.push(`${kind.slice(0, -1)} ${id}: demo handler without a contract`);
    for (const id of declared[kind]) if (!map.has(id)) problems.push(`${kind.slice(0, -1)} ${id}: contract without a demo handler`);
  }
  // Every registry entry points at a contract.
  let views = 0;
  for (const a of AGENTS) for (const v of agentViews(a)) { views++; if (!v.contract) problems.push(`registry view ${a}:${v.id}: no contract`); else if (!declared.views.has(v.contract)) problems.push(`registry view ${a}:${v.id}: contract ${v.contract} not declared`); }
  const lib = libraryItems();
  for (const i of lib) { if (!i.list && !i.open && !i.view) problems.push(`registry Library item ${i.id}: no list contract${i.table ? " (still builds its table in the screen)" : ""}`); else if (i.list && !declared.lists.has(i.list)) problems.push(`registry Library item ${i.id}: list ${i.list} not declared`); }
  const tools = allTools();
  for (const t of tools) { if (!t.action) problems.push(`registry tool ${t.id}: no action contract${t.run ? " (still builds its result in the screen)" : ""}`); else if (!declared.actions.has(t.action)) problems.push(`registry tool ${t.id}: action ${t.action} not declared`); }
  // Schedules are served by one endpoint (frame.schedules), whichever agent owns them.
  const schedules = declared.views.has("frame.schedules") ? ((await demoAdapter.view("frame.schedules" as never, {})) as unknown as { rows: unknown[] }).rows : allSchedules();
  if (!declared.views.has("frame.schedules")) problems.push(`registry schedules: no "frame.schedules" view contract`);
  const viewList = AGENTS.flatMap((a) => agentViews(a).map((v) => ({ agent: a, id: v.id, label: v.label, contract: v.contract })));
  return { problems, live, endpoints, registry: { views, library: lib.length, tools: tools.length, schedules: schedules.length }, views: viewList };
}

export default function DevContracts() {
  const [r, setR] = useState<ContractsReport | null>(null);
  useEffect(() => { void build().then((x) => { (window as unknown as { __contracts?: ContractsReport }).__contracts = x; setR(x); }, (e) => { (window as unknown as { __contracts?: unknown }).__contracts = { problems: [`build failed: ${(e as Error).message}`], live: [], endpoints: [], registry: {}, views: [] }; }); }, []);
  return <pre data-contracts={r ? "ready" : "loading"} style={{ padding: 16, fontSize: 12, whiteSpace: "pre-wrap" }}>{r ? JSON.stringify({ problems: r.problems, registry: r.registry, endpoints: r.endpoints.length }, null, 2) : "Loading…"}</pre>;
}
