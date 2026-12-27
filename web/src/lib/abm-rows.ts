"use client";
// ABM fields per Outbound account record, the same shape in the demo (lib/abm.tsx) and live (/api/abm), so Outbound's
// accounts table, the ABM section and the account page read one thing. Keyed by the Outbound record id.
import { useCallback, useEffect, useMemo, useState } from "react";
import { isLive } from "./mode";
import { abm, abmSnapshot, committee, daysInStage, programOf, stageAt, targets, trend, useAbm, type Stage, type Tier } from "./abm";
import { programChip, type TemplateKey } from "./abm-program";

export type AbmRow = {
  /** ABM's own id (demo: the record id; live: abm_accounts.id). */ accountId: string;
  /** The Outbound company record id. */ entityId: string;
  name: string; domain: string; tier: Tier; owner: string; stage: Stage; daysInStage: number; score: number; delta: number; line?: number[];
  coverage: { filled: string[]; missing: string[] }; program?: { id: string; chip: string; state: string };
};

let liveCache: { rows: AbmRow[]; at: number } | null = null;
const liveListeners = new Set<() => void>();
async function loadLive(): Promise<AbmRow[]> {
  const [a, pr] = await Promise.all([
    fetch("/api/abm/accounts", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { accounts: [] })).catch(() => ({ accounts: [] })),
    fetch("/api/abm/programs", { cache: "no-store" }).then((r) => (r.ok ? r.json() : { programs: [] })).catch(() => ({ programs: [] })),
  ]);
  const progs = new Map<string, any>();
  for (const x of (pr.programs ?? []) as any[]) { const cur = progs.get(x.accountId); if (!cur || (cur.state === "ended" && x.state !== "ended")) progs.set(x.accountId, x); }
  const rows: AbmRow[] = (a.accounts ?? []).map((x: any) => {
    const g = progs.get(x.id);
    return { accountId: x.id, entityId: x.entityId ?? x.id, name: x.name, domain: x.domain, tier: x.tier, owner: x.owner ?? "", stage: x.stage, daysInStage: x.daysInStage, score: x.score, delta: x.delta, coverage: x.coverage,
      program: g ? { id: g.id, chip: programChip(g), state: g.state } : undefined };
  });
  liveCache = { rows, at: Date.now() };
  liveListeners.forEach((l) => l());
  return rows;
}
export const reloadAbmRows = () => { if (isLive()) loadLive(); };

/** Every ABM target as a row, plus a lookup by Outbound record id. */
export function useAbmRows(): { rows: AbmRow[]; byEntity: Map<string, AbmRow>; ready: boolean; reload: () => void } {
  const p = useAbm();
  const live = isLive();
  const [, bump] = useState(0);
  useEffect(() => {
    if (!live) return;
    const l = () => bump((n) => n + 1); liveListeners.add(l);
    if (!liveCache || Date.now() - liveCache.at > 5000) loadLive();
    return () => { liveListeners.delete(l); };
  }, [live]);
  const rows = useMemo<AbmRow[]>(() => {
    if (live) return liveCache?.rows ?? [];
    return targets(p).map((a) => {
      const t = trend(p, a); const g = programOf(p, a.id); const c = committee(p, a);
      return { accountId: a.id, entityId: a.id, name: a.name, domain: a.domain, tier: a.tier!, owner: a.owner, stage: stageAt(p, a), daysInStage: daysInStage(p, a), score: t.line[13]!, delta: t.delta, line: t.line, coverage: c,
        program: g ? { id: g.id, chip: programChip(g), state: g.state } : undefined };
    });
  }, [p, live, liveCache?.at]); // eslint-disable-line react-hooks/exhaustive-deps
  const byEntity = useMemo(() => new Map(rows.map((r) => [r.entityId, r])), [rows]);
  const reload = useCallback(() => { if (live) loadLive(); }, [live]);
  return { rows, byEntity, ready: live ? !!liveCache : true, reload };
}

export type RecLite = { id: string; name: string; domain: string; employees?: number | null; country?: string | null };
async function post(path: string, body: unknown) {
  const r = await fetch(path, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "That didn't work. Try again.");
  return j;
}

/** Add Outbound records to ABM with a tier. */
export async function addToAbm(recs: RecLite[], tier: Tier): Promise<string> {
  if (!isLive()) { const n = abm.addTargets(recs.map((r) => ({ id: r.id, name: r.name, domain: r.domain, employees: r.employees ?? null, country: r.country ?? null })), tier); return `Added ${n} to ABM`; }
  const j = await post("/api/abm/accounts", { picks: recs.map((r) => ({ entityId: r.id, domain: r.domain, tier })) });
  await loadLive();
  return `Added ${j.added ?? recs.length} to ABM`;
}

/** Start a 1:1 program on each record (adds it to ABM as tier 1 first if it isn't a target). Returns the first program id. */
export async function startPrograms(recs: RecLite[], template: TemplateKey): Promise<string | null> {
  if (!isLive()) {
    abm.addTargets(recs.filter((r) => !abmHas(r.id)).map((r) => ({ id: r.id, name: r.name, domain: r.domain, employees: r.employees ?? null, country: r.country ?? null })), 1);
    let first: string | null = null;
    for (const r of recs) { const id = abm.startProgram(r.id, template); first ??= id; }
    return first;
  }
  const j = await post("/api/abm/programs", { entityIds: recs.map((r) => r.id), domains: recs.map((r) => r.domain), template });
  await loadLive();
  return j.programs?.[0]?.id ?? null;
}
const abmHas = (id: string) => abmSnapshot().accounts.some((a) => a.id === id && a.tier);
