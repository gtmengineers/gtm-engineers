"use client";
import { t } from "@/lib/i18n";

// Search results in one shape for the chat, the greeting and the Rankings artifact. Live: the company's own
// Search Console (last 28 days vs the 28 before, as the current Search screen reads it). Demo: the demo numbers.
import { useEffect, useMemo, useState } from "react";
import { isLive } from "@/lib/mode";
import { performance } from "@/lib/performance";
import type { State } from "@/lib/types";

import { live as callLive } from "./live";
export type Move = { keyword: string; pos: number; delta: number; url?: string; volume?: number; impressions?: number };
export type Pt = { label: string; clicks: number; impressions: number; position: number };
export type Numbers = {
  ready: boolean;
  /** Search Console connected (live: it answered). */
  connected: boolean;
  period: string;
  /** "Last 7 days" (demo, weekly) or "Last 28 days" (Search Console): every number on screen says which. */
  periodLabel: string;
  clicks: { now: number; before: number };
  impressions: { now: number; before: number };
  position: { now: number; before: number };
  ctr: number;
  ctrBefore: number;
  moves: Move[];
  points: Pt[];
  /** Pages losing clicks (the Refresh a page flow). */
  losing: { url: string; clicks: number; change: number; pos: number | null }[];
  /** The period the losing pages are measured over ("Last 28 days"). */
  losingLabel: string;
  queries: { key: string; clicks: number; impressions: number; position: number; dPosition: number | null }[];
  /** Pages that could do better (Improve an existing page): on page one's edge or page two (positions 4–20)
   *  with searches behind them, most impressions first; rising = its position got better against the 28 days before. */
  improvable: { url: string; clicks: number; impressions: number; pos: number; dPos: number | null; rising: boolean }[];
  /** Every Search Console page, by path, for a page's own numbers (the 28-day watch). */
  pageNow: Record<string, { clicks: number; impressions: number; pos: number }>;
  error?: string;
};

type Live = { totals: { clicks: number; impressions: number; ctr: number; position: number }; before: { clicks: number; impressions: number; ctr: number; position: number };
  days?: { date: string; clicks: number; impressions: number; position: number }[];
  queries: { key: string; clicks: number; impressions: number; position: number; dPosition: number | null }[];
  pages?: { key: string; clicks: number; impressions: number; position: number; dClicks: number | null; dPosition: number | null }[] };

export function useSearchNumbers(s: State): Numbers {
  const site = s.context?.site ?? "";
  const [live, setLive] = useState<Live | null | { error: string }>(null);
  useEffect(() => {
    if (!isLive() || !site) return; let on = true;
    callLive("search.live.performance", { domain: site })
      .then((r) => { const j = r.body ?? {}; if (on) setLive(r.ok && j.data ? j.data : { error: j.error ?? t("Search Console isn't connected") }); })
      .catch(() => on && setLive({ error: t("Search Console didn't answer") }));
    return () => { on = false; };
  }, [site]);
  const demo = useMemo(() => (isLive() ? null : performance(s)), [s]);

  if (isLive()) {
    // No site yet: nothing to ask Search Console about, so it's ready (empty) rather than waiting forever (the greeting
    // and its first-step card wait for ready).
    if (!live) return { ready: !site, connected: false, period: t("28 days"), periodLabel: t("Last 28 days"), losingLabel: t("Last 28 days"), clicks: { now: 0, before: 0 }, impressions: { now: 0, before: 0 }, position: { now: 0, before: 0 }, ctr: 0, ctrBefore: 0, moves: [], points: [], losing: [], queries: [], improvable: [], pageNow: {} };
    if ("error" in live) return { ready: true, connected: false, error: live.error, period: t("28 days"), periodLabel: t("Last 28 days"), losingLabel: t("Last 28 days"), clicks: { now: 0, before: 0 }, impressions: { now: 0, before: 0 }, position: { now: 0, before: 0 }, ctr: 0, ctrBefore: 0, moves: [], points: [], losing: [], queries: [], improvable: [], pageNow: {} };
    const moves = live.queries.filter((q) => q.dPosition && q.impressions >= 3).sort((a, b) => Math.abs(b.dPosition!) - Math.abs(a.dPosition!)).slice(0, 8)
      .map((q) => ({ keyword: q.key, pos: Math.round(q.position), delta: -Math.round(q.dPosition!), impressions: q.impressions }));
    const points = (live.days ?? []).map((d) => ({ label: new Date(d.date).toLocaleDateString("en-US", { month: "short", day: "numeric" }), clicks: d.clicks, impressions: d.impressions, position: Math.round(d.position * 10) / 10 }));
    // Losing means a real drop: at least 5 clicks and 15% of what it had (QA2: "1 fewer" listed as losing).
    const losing = (live.pages ?? []).filter((p) => isLosing(p.clicks, p.dClicks ?? 0)).sort((a, b) => (a.dClicks ?? 0) - (b.dClicks ?? 0)).slice(0, 6)
      .map((p) => ({ url: p.key.replace(/^https?:\/\/[^/]+/, "") || "/", clicks: p.clicks, change: p.dClicks ?? 0, pos: p.position ? Math.round(p.position) : null }));
    const path = (u: string) => u.replace(/^https?:\/\/[^/]+/, "") || "/";
    const improvable = (live.pages ?? []).filter((p) => p.position >= 3.5 && p.position <= 20.5 && p.impressions >= 10)
      .sort((a, b) => b.impressions - a.impressions).slice(0, 12)
      .map((p) => ({ url: path(p.key), clicks: p.clicks, impressions: p.impressions, pos: Math.round(p.position * 10) / 10, dPos: p.dPosition, rising: (p.dPosition ?? 0) <= -1 }));
    const pageNow = Object.fromEntries((live.pages ?? []).map((p) => [path(p.key), { clicks: p.clicks, impressions: p.impressions, pos: Math.round(p.position * 10) / 10 }]));
    return { ready: true, connected: true, period: t("28 days"), periodLabel: t("Last 28 days"), losingLabel: t("Last 28 days"), clicks: { now: live.totals.clicks, before: live.before.clicks }, impressions: { now: live.totals.impressions, before: live.before.impressions },
      position: { now: Math.round(live.totals.position * 10) / 10, before: Math.round(live.before.position * 10) / 10 }, ctr: Math.round(live.totals.ctr * 1000) / 10, ctrBefore: Math.round(live.before.ctr * 1000) / 10, moves, points, losing, queries: live.queries, improvable, pageNow };
  }

  const perf = demo!;
  const last = perf.weeks.at(-1)!, prev = perf.weeks.at(-5)!;
  const moves = perf.tracked.filter((t) => t.pos && t.w1).sort((a, b) => Math.abs(b.w1) - Math.abs(a.w1)).slice(0, 8)
    .map((t) => ({ keyword: t.keyword, pos: t.pos!, delta: t.w1, url: t.url, volume: t.volume }));
  return {
    ready: true, connected: s.connections.searchConsole, period: t("this week"), periodLabel: t("Last 7 days"),
    clicks: { now: last.clicks, before: prev.clicks }, impressions: { now: last.impressions, before: prev.impressions },
    position: { now: last.position, before: prev.position }, ctr: last.ctr, ctrBefore: prev.ctr, moves,
    points: perf.weeks.map((w) => ({ label: w.label, clicks: w.clicks, impressions: w.impressions, position: w.position })),
    losing: perf.declining.filter((d) => isLosing(d.clicks, d.change)).map((d) => ({ url: d.url, clicks: d.clicks, change: d.change, pos: d.pos })), losingLabel: t("Last 28 days"),
    queries: perf.tracked.filter((t) => t.pos).map((t) => ({ key: t.keyword, clicks: 0, impressions: 0, position: t.pos!, dPosition: -t.w1 })),
    improvable: [], pageNow: {},
  };
}

export const pct = (now: number, before: number) => (before ? Math.round(((now - before) / before) * 100) : 0);

/** Answers that name competitors and not you, one row per question with every assistant that left you out (QA2: rows
 *  only ever said "AI Overview", the last one kept). */
export function missingByQuestion(answers: import("@/lib/aivis").Answer[]): { question: string; engines: string[]; brands: string[] }[] {
  const m = new Map<string, { question: string; engines: string[]; brands: string[] }>();
  for (const a of answers) {
    if (a.youAt || !a.brands.length) continue;
    const r = m.get(a.question) ?? { question: a.question, engines: [], brands: [] };
    if (!r.engines.includes(a.engine)) r.engines.push(a.engine);
    for (const b of a.brands) if (!r.brands.includes(b)) r.brands.push(b);
    m.set(a.question, r);
  }
  return [...m.values()].sort((a, b) => b.engines.length - a.engines.length);
}

/** A page is losing clicks when the drop is real: at least 5 clicks and 15% of what it had before. */
export const isLosing = (clicksNow: number, change: number) => change <= -5 && -change >= 0.15 * (clicksNow - change);
