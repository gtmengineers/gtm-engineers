"use client";
import { everyVisible } from "@/lib/poll";
// /ai/<tab>. The Prompts tab's address is /ai/prompts (its key is "questions"); anything unknown opens Overview, so
// deep links never land on an empty page. Live: the weekly checks' answers, built into the same view with
// lib/aivis-live.ts; before the first check, "First check runs Monday" with Run now.
import { useParams } from "next/navigation";
import { useCallback, useEffect, useMemo, useState } from "react";
import { Shell } from "@/components/shell";
import { LiveEmpty } from "@/components/live-empty";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { visFromChecks, type AiRow } from "@/lib/aivis-live";
import { AiVisibility, tabFromSlug } from "@/components/ai-visibility";
import { PromptPanel } from "@/components/panels";
import { Section } from "@/components/ui";

export default function AiTab() {
  const { tab } = useParams<{ tab: string }>();
  if (isLive()) return <LiveAi tab={tab} />;
  return <AiVisibility tab={tabFromSlug(tab)} />;
}

type Got = { rows: AiRow[]; progress: { done: number; total: number } };

function LiveAi({ tab }: { tab: string }) {
  const s = useStore();
  const [d, setD] = useState<Got | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    try {
      const r = await fetch("/api/search/ai-visibility", { cache: "no-store" }); const j = await r.json().catch(() => ({}));
      // An answer cut off halfway (the page moved on) isn't data: what's shown stays.
      if (r.ok) { if (j.rows && j.progress) { setD(j); setErr(null); } else setErr("Couldn't load AI answers. Try again."); } else setErr(j.error ?? "Couldn't load AI answers. Try again.");
    } catch { setErr("You're offline."); }
  }, []);
  useEffect(() => { load(); }, [load]);
  const running = busy || (!!d && d.progress.done > 0 && d.progress.done < d.progress.total);
  // While a check runs, look again every 10 seconds.
  useEffect(() => { if (!running) return; return everyVisible(load, 10_000); }, [running, load]);
  const runNow = async () => {
    setBusy(true);
    const r = await fetch("/api/search/ai-visibility", { method: "POST" }).catch(() => null); const j = await r?.json().catch(() => ({}));
    if (!r || !r.ok) { setBusy(false); setErr(j?.error ?? "Couldn't start that. Try again in a minute."); return; }
    setTimeout(load, 3000);
  };
  useEffect(() => { if (busy && d && d.progress.done >= d.progress.total && d.progress.total > 0) setBusy(false); }, [busy, d]);
  const vis = useMemo(() => (d?.rows.length ? visFromChecks(d.rows, s) : null), [d, s]);

  const prog = d && running ? ` · checking ${d.progress.done} of ${d.progress.total}` : "";
  if (!d && !err) return <Shell><LiveEmpty title="AI visibility" icon="sparkles" heading="Loading" text="" /></Shell>;
  if (!vis) {
    const none = !s.prompts.length;
    return <Shell><LiveEmpty title="AI visibility" icon="sparkles"
      heading={running ? `Asking the assistants${prog}` : "First check runs Monday"}
      text={err ?? (none ? "Add the prompts your buyers ask first." : `${s.prompts.length} prompts · ChatGPT, Gemini, AI Overview · 3 runs each`)}
      extra={none || running ? undefined : <button className="btn primary" onClick={runNow}>Run now</button>} />
      <div id="manage" style={{ scrollMarginTop: 80 }}><Section title="Manage prompts"><PromptPanel /></Section></div></Shell>;
  }
  return <AiVisibility tab={tabFromSlug(tab)} data={vis} note={err ?? (prog || undefined)} />;
}
