"use client";
// How often a connected source's numbers refresh: the company picks, per source, and can Sync now or pause.
// A control, not a history line (schedules are controls): the current choice, when it last ran, when it runs next.
import { useCallback, useEffect, useState } from "react";
import { sharedJson } from "@/lib/poll";

export const SYNC_SOURCE: Record<string, string> = {
  "google-ads": "google_ads", "meta-ads": "meta_ads", "linkedin-ads": "linkedin_ads", analytics: "google_analytics",
  "search-console": "search_console", hubspot: "hubspot", "zoho-crm": "zoho_crm", "bing-webmaster": "bing_webmaster",
};
const CHOICES: [number, string][] = [[60, "Every hour"], [360, "Every 6 hours"], [1440, "Once a day"], [2880, "Every 2 days"], [10080, "Once a week"]];
const DEMO_DEFAULT: Record<string, number> = { google_ads: 60, meta_ads: 60, linkedin_ads: 60, hubspot: 60, zoho_crm: 60 };
type S = { source: string; everyMinutes: number; isDefault: boolean; defaultMinutes: number; lastSyncAt: string | null; nextRunAt: string | null; status: string; enabled: boolean; lastError: string | null };

const ago = (iso: string | null) => { if (!iso) return "not yet"; const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`; };
const when = (iso: string | null) => { if (!iso) return ""; const d = new Date(iso); const today = d.toDateString() === new Date().toDateString(); return today ? d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" }) : d.toLocaleString("en-US", { weekday: "short", hour: "numeric", minute: "2-digit" }); };

export function SyncEvery({ tool, live }: { tool: string; live: boolean }) {
  const source = SYNC_SOURCE[tool];
  const [s, setS] = useState<S | null>(null); const [admin, setAdmin] = useState(true);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const load = useCallback(async () => {
    if (!source) return;
    if (!live) {
      const def = DEMO_DEFAULT[source] ?? 1440;
      setS((x) => x ?? { source, everyMinutes: def, isDefault: true, defaultMinutes: def, lastSyncAt: new Date(Date.now() - 18 * 60_000).toISOString(), nextRunAt: new Date(Date.now() + (def - 18) * 60_000).toISOString(), status: "ok", enabled: true, lastError: null });
      return;
    }
    const j: any = await sharedJson("/api/wh/schedule", 15_000).catch(() => null);
    if (!j) return; setAdmin(!!j.admin); setS((j.sources ?? []).find((x: S) => x.source === source) ?? null);
  }, [source, live]);
  useEffect(() => { void load(); }, [load]);
  if (!source || !s) return null;

  const post = async (body: object, demo: (x: S) => S) => {
    setBusy(true); setErr("");
    if (!live) { await new Promise((r) => setTimeout(r, 300)); setS((x) => x && demo(x)); setBusy(false); return; }
    const r = await fetch("/api/wh/schedule", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ source, ...body }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy(false);
    if (!r?.ok) { setErr(j.error ?? "Couldn't save · try again"); return; }
    setS((j.sources ?? []).find((x: S) => x.source === source) ?? s);
  };
  const label = CHOICES.find(([m]) => m === s.everyMinutes)?.[1] ?? `Every ${Math.round(s.everyMinutes / 60)} h`;

  return (
    <div className="liwho">
      <div className="liwho-txt">
        <span className="small">Numbers refresh{" "}
          {admin ? (
            <select className="input" aria-label="How often numbers refresh" value={s.everyMinutes} disabled={busy || !s.enabled}
              onChange={(e) => { const m = Number(e.target.value); void post({ every: m }, (x) => ({ ...x, everyMinutes: m, isDefault: m === x.defaultMinutes, nextRunAt: new Date(Math.max(Date.now() + 30_000, (x.lastSyncAt ? new Date(x.lastSyncAt).getTime() : Date.now()) + m * 60_000)).toISOString() })); }}
              style={{ display: "inline-block", width: "auto", padding: "2px 6px", marginInline: 4 }}>
              {CHOICES.map(([m, l]) => <option key={m} value={m}>{l}{m === s.defaultMinutes ? " (default)" : ""}</option>)}
            </select>
          ) : <b> {label.toLowerCase()} </b>}
          <span className="dim">· synced {ago(s.lastSyncAt)}{s.enabled ? (s.nextRunAt ? ` · next ${when(s.nextRunAt)}` : "") : " · paused"}</span>
        </span>
        {err && <span className="tiny" style={{ color: "var(--er)" }} role="alert">{err}</span>}
      </div>
      {admin && (
        <span className="row" style={{ gap: 6 }}>
          {s.enabled && <button className="btn ghost small" disabled={busy} onClick={() => post({ action: "now" }, (x) => ({ ...x, nextRunAt: new Date(Date.now() + 5_000).toISOString() }))}>Sync now</button>}
          <button className="btn ghost small" disabled={busy} title={s.enabled ? "Stop refreshing for now · what's there stays" : "Start refreshing again"} onClick={() => post({ action: s.enabled ? "pause" : "resume" }, (x) => ({ ...x, enabled: !x.enabled }))}>{s.enabled ? "Pause" : "Resume"}</button>
        </span>
      )}
    </div>
  );
}
