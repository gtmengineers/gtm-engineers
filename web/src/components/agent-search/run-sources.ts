"use client";
import { t } from "@/lib/i18n";

// The money history, for the chat-first screens (SPEC decision 1).
//
// Every paid run settles with the data tools it actually tried on its charge (pipeline/engine/providers/attempts.ts),
// and /api/credits/history hands them back as `steps`. The old Search reads them in History (components/wallet.tsx):
// "Answered by DataForSEO after Serpstat refused", opening into the whole chain. Chat-first showed a price with no
// tool behind it. This is the one place the chat-first screens read that history, so Spend and Competitors name the
// same tools the brief and the keyword plan do.
//
// Demo: the same shape from Fernway's made-up month, so the screens are walkable without a paid call.
// Never the gateway, treg or any reseller: nothing here reads a provider slug, only the tool names a run recorded.
import { useEffect, useState } from "react";
import { isLive } from "@/lib/mode";
import { backupLineOf, demoMonthCharges } from "@/lib/search-sources";
import type { PlanSources, SourceStep } from "@/lib/types";

import { live } from "./live";
export type RunCharge = { id: string; at: string; what: string; usd: number; action?: string; sources: PlanSources };

/** One cheap read per page load, shared by every screen that asks. Cleared when the tab is gone. */
let cache: Promise<RunCharge[]> | null = null;

const toSources = (steps: SourceStep[]): PlanSources => ({ steps, line: backupLineOf(steps) });

/** Live: this company's charges that recorded a chain, newest first. A failure is an empty history, never a guess. */
async function loadLive(): Promise<RunCharge[]> {
  const r = await live("search.live.creditsHistory", {}).catch(() => null);
  if (!r?.ok) return [];
  const j = r.body as { rows?: unknown[] } | null;
  const rows = Array.isArray(j?.rows) ? j.rows : [];
  return rows
    .filter((x): x is { kind: string; steps?: SourceStep[] } & RunCharge => !!x && typeof x === "object" && (x as { kind?: string }).kind === "charge")
    .filter((x) => Array.isArray(x.steps) && x.steps.length > 0)
    .map((x) => ({ id: String(x.id), at: String(x.at), what: String(x.what ?? t("A run")), usd: Number(x.usd) || 0, action: x.action, sources: toSources(x.steps as SourceStep[]) }));
}

export function loadRunCharges(): Promise<RunCharge[]> {
  if (!isLive()) return Promise.resolve(demoMonthCharges() as RunCharge[]);
  cache ??= loadLive().catch(() => []);
  return cache;
}

/** Every paid run with a recorded chain, newest first. `null` while it is still being read. */
export function useRunCharges(): RunCharge[] | null {
  const [rows, setRows] = useState<RunCharge[] | null>(isLive() ? null : (demoMonthCharges() as RunCharge[]));
  useEffect(() => {
    if (!isLive()) return;
    let on = true;
    void loadRunCharges().then((x) => { if (on) setRows(x); });
    return () => { on = false; };
  }, []);
  return rows;
}

/**
 * The newest recorded chain for one kind of run ("search.competitor_research"), or null when nothing paid has run
 * that way yet — an empty state, not an invented chain. `fallback` is the demo's own chain for that run.
 */
export function useRunSources(action: string, fallback?: () => PlanSources): PlanSources | null {
  const rows = useRunCharges();
  if (!isLive()) return fallback ? fallback() : null;
  if (!rows) return null;
  return rows.find((r) => r.action === action)?.sources ?? null;
}
