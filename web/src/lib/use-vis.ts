"use client";
// AI visibility for screens that show a slice of it (Search overview, Competitors, Board, Recommendations).
// Demo: the demo math (lib/aivis.ts). Live: the weekly checks' answers (/api/search/ai-visibility → lib/aivis-live.ts),
// or nothing measured yet, never the demo answers.
import { useEffect, useMemo, useState } from "react";
import { aiVisibility, EMPTY_VIS, type Vis } from "./aivis";
import { visFromChecks, type AiRow } from "./aivis-live";
import { isLive } from "./mode";
import type { State } from "./types";

export function useVis(s: State): Vis {
  const [rows, setRows] = useState<AiRow[] | null>(null);
  useEffect(() => {
    if (!isLive()) return; let on = true;
    fetch("/api/search/ai-visibility", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => { if (on) setRows(Array.isArray(j?.rows) ? j.rows : []); }).catch(() => on && setRows([]));
    return () => { on = false; };
  }, []);
  return useMemo(() => (isLive() ? (rows?.length ? visFromChecks(rows, s) : EMPTY_VIS) : aiVisibility(s)), [s, rows]);
}
