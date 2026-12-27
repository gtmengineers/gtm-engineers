// Search & AI live: the browser's side of the job runner. Live mode only; the demo never calls these.
// startJob asks the server for a job (the cost is held there); pollJobs reads where they've got to.
import { refreshCredits, showOutOfCredits } from "@/components/credits";

export type JobKind = "plan" | "research" | "outline" | "draft" | "revise" | "page_check" | "audit" | "check_live" | "serp" | "keywords" | "outreach" | "import";
export type JobView = { id: string; kind: JobKind; ref: string; status: "queued" | "running" | "done" | "failed" | "waiting_ai"; result?: any; error?: string; /** What a finished run really cost, in dollars. */ costUsd?: number };

/** The workspace's open jobs, keyed `kind:ref` so each page has at most one of each kind in flight. */
export type LiveJob = { id: string; kind: JobKind; ref: string; at: number; error?: string };
export const jobKey = (kind: JobKind, ref: string) => `${kind}:${ref}`;

export async function startJob(kind: JobKind, ref: string, input: unknown): Promise<{ id: string } | { error: string; out?: boolean }> {
  try {
    const r = await fetch("/api/search/jobs", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ kind, ref, input }) });
    const j = await r.json().catch(() => ({}));
    if (r.status === 402) { showOutOfCredits(j.error); return { error: j.error || "Not enough in your wallet · Add money in Settings › Plan & usage", out: true }; }
    if (!r.ok || !j.id) return { error: j.error || "Couldn't start that. Try again in a minute." };
    void refreshCredits();
    return { id: j.id };
  } catch {
    return { error: "You're offline. It'll start when you're back." };
  }
}

export async function pollJobs(ids: string[]): Promise<JobView[] | null> {
  if (!ids.length) return [];
  try {
    const r = await fetch(`/api/search/jobs?ids=${ids.join(",")}`, { cache: "no-store" });
    if (!r.ok) return null;
    return ((await r.json()).jobs ?? []) as JobView[];
  } catch { return null; }
}
