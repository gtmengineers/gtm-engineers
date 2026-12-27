"use client";
// Tools › SERP analyzer, Keyword research and Check a page run as background jobs, saved per company.
// Live: each run is a search_jobs row on the server (started_at, input, status, result); this hook lists the
// screen's recent runs, polls the ones still running (only while the tab is visible), and reads a finished one's
// result by id, so leaving the page and coming back picks the run up again, and reopening a saved run never pays twice.
// Demo: the runs live in the workspace (s.toolRuns) and finish on the engine tick.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { everyVisible } from "@/lib/poll";
import { pollJobs, startJob } from "@/lib/search-live";
import { act, useStore } from "@/lib/store";

export type ToolKind = "serp" | "keywords" | "page_check";
export type ToolRun = { id: string; ref: string; status: "running" | "done" | "failed"; startedAt: string; doneAt?: string; error?: string; input: Record<string, unknown>; doneId?: string; score?: number };
type Server = { id: string; ref: string; status: string; input: Record<string, unknown>; error?: string; startedAt: string; finishedAt: string; doneId?: string; doneAt?: string; score?: number };

const statusOf = (s: string): ToolRun["status"] => (s === "queued" || s === "running" ? "running" : s === "done" ? "done" : "failed");

export function useToolRuns(kind: ToolKind, live: boolean) {
  const s = useStore();
  const [list, setList] = useState<ToolRun[]>([]);
  const [loaded, setLoaded] = useState(!live);
  const [results, setResults] = useState<Record<string, unknown>>({});
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);

  const load = useCallback(async () => {
    try {
      const r = await fetch(`/api/search/jobs?kind=${kind}`, { cache: "no-store" });
      const j = r.ok ? await r.json() : null;
      if (!alive.current || !j) return;
      setList((j.recent as Server[]).map((x) => ({ id: x.id, ref: x.ref, status: statusOf(x.status), startedAt: x.startedAt, doneAt: x.doneAt, error: x.error, input: x.input ?? {}, doneId: x.doneId, score: x.score })));
    } catch { /* offline: keep what's on screen */ }
    finally { if (alive.current) setLoaded(true); }
  }, [kind]);
  useEffect(() => { if (live) void load(); }, [live, load]);

  // Poll the runs still going; when one finishes, keep its result and read the list again.
  const running = list.filter((r) => r.status === "running").map((r) => r.id).join(",");
  useEffect(() => {
    if (!live || !running) return;
    return everyVisible(async () => {
      const js = await pollJobs(running.split(","));
      if (!alive.current || !js) return;
      const done = js.filter((j) => j.status !== "queued" && j.status !== "running");
      if (!done.length) return;
      setResults((x) => ({ ...x, ...Object.fromEntries(done.filter((j) => j.status === "done").map((j) => [j.id, j.result])) }));
      void load();
    }, 3000);
  }, [live, running, load]);

  const demoRuns = useMemo<ToolRun[]>(() => (live || kind === "page_check" ? [] : (s.toolRuns ?? []).filter((r) => r.kind === kind)
    .map((r) => ({ id: r.id, ref: r.ref, status: r.state, startedAt: r.startedAt, doneAt: r.doneAt, input: {}, ...(r.state === "done" ? { doneId: r.id } : {}) }))), [live, kind, s.toolRuns]);
  const runs = live ? list : demoRuns;

  /** Read a finished run's saved result (no new job, no charge). */
  const open = useCallback(async (ref: string) => {
    const r = list.find((x) => x.ref === ref);
    if (!live || !r?.doneId || r.doneId in results) return;
    const js = await pollJobs([r.doneId]);
    const j = js?.find((x) => x.id === r.doneId);
    if (alive.current && j?.status === "done") setResults((x) => ({ ...x, [j.id]: j.result }));
  }, [live, list, results]);

  /** Start a run (charged once on the server; asking again while it's running joins the same job). Returns an error, if any. */
  const start = useCallback(async (ref: string, input: Record<string, unknown>): Promise<string | null> => {
    if (!live) { if (kind !== "page_check") act.runTool(kind, ref); return null; }
    const now = new Date().toISOString();
    const r = await startJob(kind, ref, input);
    if (!("id" in r)) return r.error;
    if (alive.current) setList((xs) => [{ id: r.id, ref, status: "running", startedAt: now, input, doneId: xs.find((x) => x.ref === ref)?.doneId, doneAt: xs.find((x) => x.ref === ref)?.doneAt }, ...xs.filter((x) => x.ref !== ref)]);
    return null;
  }, [live, kind]);

  /** Back on the page: the run still going, or one that finished in the last 15 minutes (while you were away). */
  const pickUp = (): string | undefined => {
    const going = runs.find((r) => r.status === "running"); if (going) return going.ref;
    const last = runs[0]; return last?.doneId && last.doneAt && Date.now() - Date.parse(last.doneAt) < 15 * 60_000 ? last.ref : undefined;
  };
  const runFor = (ref: string | null) => (ref ? runs.find((r) => r.ref === ref) : undefined);
  const resultFor = (ref: string | null) => { const r = runFor(ref); return r?.doneId ? results[r.doneId] : undefined; };
  return { loaded, runs, start, open, runFor, resultFor, pickUp };
}

/** "Nov 17, 3:04 PM" */
export const whenRan = (iso?: string) => (iso ? new Date(iso).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) : "");
