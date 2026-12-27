"use client";
// The wallet's shared store (who I am for credits, the out-of-credits message), kept apart from the old app's
// components so the new screens (app/agent, components/agent-*) can use it without importing them.
import { useEffect, useSyncExternalStore } from "react";

/** From /api/credits/me. Amounts in cents (shown with cents() from lib/money). */
export type Me = { review?: boolean; locked?: string[]; numbers: boolean; staff: boolean; pctUsed: number; alertAtPct: number; out: boolean; low?: boolean; agents: { agent: string; pct: number; used?: number }[];
  balance?: number; available?: number; used?: number; allowance?: number; prices?: Record<string, number> };

// A tiny shared store: who I am for credits, and whether the out-of-credits banner is up.
let me: Me | null = null; let outMsg = ""; let loading = false;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
export const subscribe = (f: () => void) => { subs.add(f); return () => subs.delete(f); };
export const LIVE = process.env.NEXT_PUBLIC_APP_MODE === "live";
export const NOT_ENOUGH = "Not enough in your wallet · Add money in Settings › Plan & usage";

export async function refreshCredits() {
  if (loading) return; loading = true;
  try { const r = await fetch("/api/credits/me", { cache: "no-store" }); if (r.ok) { me = await r.json(); emit(); } } catch { /* offline demo: no credits shown */ }
  loading = false;
}

export function useCredits(): Me | null {
  const v = useSyncExternalStore(subscribe, () => me, () => null);
  useEffect(() => { if (!me) void refreshCredits(); }, []);
  return v;
}

/** Modules this company hasn't unlocked. Empty until the server answers. The demo locks none, unless
 *  NEXT_PUBLIC_DEMO_LOCKED lists some (e.g. "social,outbound") to preview the locked screens locally. */
const DEMO_LOCKED = (process.env.NEXT_PUBLIC_DEMO_LOCKED ?? "").split(",").map((x) => x.trim()).filter(Boolean);
export function useLocked(): Set<string> {
  const m = useCredits();
  return new Set(LIVE ? m?.locked ?? [] : DEMO_LOCKED);
}

/** The out-of-credits banner's message ("" = hidden). */
export const getOut = () => outMsg;
export function setOut(m: string) { outMsg = m; emit(); }

/** The last /api/credits/me answer without subscribing (lib/job-price reads prices from it). */
export const peekCredits = (): Me | null => me;
