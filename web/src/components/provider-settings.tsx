"use client";
// Settings › Providers: one row per job that more than one provider can do. The company's default (Best pick =
// the router chooses), whether a miss tries the next provider, and the price range. Members see it read-only.
import { useEffect, useMemo, useState } from "react";
import { Icon } from "@/components/icons";
import { AgentMark } from "@/components/agent-mark";
import { Empty, ErrorLine } from "@/components/ui";
import { AREAS } from "@/components/budgets";
import { money } from "@/lib/money";

type Choice = { provider: string; name: string; usd: number; perSuccess: boolean; works: number | null; hits: number | null; secs: number | null };
type Job = { job: string; name: string; tools: string[]; agents: string[]; choices: Choice[]; pref: { provider: string | null; fallback: boolean; setBy: string } | null };
const AREA_NAME = Object.fromEntries(AREAS) as Record<string, string>;

export function ProviderSettings() {
  const [d, setD] = useState<{ canSet: boolean; jobs: Job[] } | null>(null); const [err, setErr] = useState("");
  const [area, setArea] = useState("");
  useEffect(() => { fetch("/api/providers", { cache: "no-store" }).then((r) => r.json()).then((j) => j.jobs ? setD(j) : setErr(j.error ?? "Couldn't load")).catch(() => setErr("Couldn't load")); }, []);
  const counts = useMemo(() => { const c: Record<string, number> = {}; for (const j of d?.jobs ?? []) for (const a of j.agents) c[a] = (c[a] ?? 0) + 1; return c; }, [d]);
  if (err) return <ErrorLine>{err}</ErrorLine>;
  if (!d) return <p className="small dim">Loading…</p>;
  if (!d.jobs.length) return <Empty icon="plug" title="Nothing to pick yet" text="Jobs with more than one provider show here." />;
  const save = async (job: string, patch: { provider?: string | null; fallback?: boolean }) => {
    const cur = d.jobs.find((j) => j.job === job)!;
    const next = { provider: patch.provider !== undefined ? patch.provider : cur.pref?.provider ?? null, fallback: patch.fallback ?? cur.pref?.fallback ?? true, setBy: "you" };
    setD({ ...d, jobs: d.jobs.map((j) => j.job === job ? { ...j, pref: next } : j) });
    const r = await fetch("/api/providers", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ job, provider: next.provider, fallback: next.fallback }) }).catch(() => null);
    if (!r?.ok) setErr((await r?.json().catch(() => ({})))?.error ?? "Couldn't save");
  };
  const shown = d.jobs.filter((j) => !area || j.agents.includes(area));
  return (
    <div className="col" style={{ gap: 14 }}>
      <div className="chips apchips" role="tablist" aria-label="Agent">
        <button role="tab" aria-selected={!area} className={!area ? "on" : ""} onClick={() => setArea("")}>All {d.jobs.length}</button>
        {AREAS.filter(([k]) => counts[k]).map(([k, l]) => <button key={k} role="tab" aria-selected={area === k} className={area === k ? "on" : ""} onClick={() => setArea(k)}>{l} {counts[k]}</button>)}
      </div>
      <div className="tablewrap"><table className="table">
        <thead><tr><th>Job</th><th>Used by</th><th>Default</th><th style={{ textAlign: "right" }}>Price</th><th title="When the provider finds nothing or fails, ask the next one">If it misses</th></tr></thead>
        <tbody>{shown.map((j) => {
          const lo = Math.min(...j.choices.map((c) => c.usd)), hi = Math.max(...j.choices.map((c) => c.usd));
          const p = j.pref?.provider ? j.choices.find((c) => c.provider === j.pref!.provider) : null;
          return <tr key={j.job}>
            <td style={{ minWidth: 200 }}><b style={{ fontWeight: 500 }}>{j.name}</b><div className="tiny dim">{j.choices.length} providers</div>{j.tools.length > 1 && <div className="tiny dim">{j.tools.join(", ")}</div>}</td>
            <td><span className="row" style={{ gap: 8, flexWrap: "wrap" }}>{j.agents.map((a) => <span key={a} className="row tiny" style={{ gap: 4, whiteSpace: "nowrap" }}><AgentMark agent={a} size={14} />{AREA_NAME[a] ?? a}</span>)}</span></td>
            <td>{d.canSet ? <DefaultPick j={j} onPick={(v) => save(j.job, { provider: v })} /> : <span>{p?.name ?? "Best pick"}</span>}
              {j.pref?.provider && j.pref.setBy && <div className="tiny dim">set by {j.pref.setBy}</div>}</td>
            <td className="num" style={{ textAlign: "right", whiteSpace: "nowrap" }}>{p ? money(p.usd) : `${money(lo)}–${money(hi)}`}</td>
            <td><label className="row small" style={{ gap: 6, whiteSpace: "nowrap", flexWrap: "nowrap" }}><input type="checkbox" disabled={!d.canSet} checked={j.pref?.fallback ?? true} onChange={(e) => save(j.job, { fallback: e.target.checked })} />{(j.pref?.fallback ?? true) ? "Try the next" : "Stop"}</label></td>
          </tr>;
        })}</tbody>
      </table></div>
      <p className="tiny dim" style={{ margin: 0 }}>Prices and success rates update daily. A pick on a run is for that run; &ldquo;Make … our default&rdquo; saves it here.</p>
    </div>
  );
}

/** The default for one job: the app's own pick menu (no browser dropdown). */
function DefaultPick({ j, onPick }: { j: Job; onPick: (provider: string | null) => void }) {
  const [open, setOpen] = useState(false);
  useEffect(() => { if (!open) return; const c = () => setOpen(false); addEventListener("click", c); return () => removeEventListener("click", c); }, [open]);
  const cur = j.pref?.provider ? j.choices.find((c) => c.provider === j.pref!.provider) : null;
  const pct = (x: number | null) => x === null ? "" : ` · ${Math.floor(x * 1000) / 10}%`;
  return (
    <span className="bud-pay" onClick={(e) => e.stopPropagation()}>
      <button type="button" className="btn small" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>{cur?.name ?? "Best pick"}<Icon name="down" size={12} /></button>
      {open && <span className="bud-menu" role="menu" style={{ left: 0, right: "auto", maxHeight: 320, overflowY: "auto" }}>
        <button role="menuitemradio" aria-checked={!cur} onClick={() => { setOpen(false); onPick(null); }}>{!cur ? "✓ " : ""}Best pick<span className="dim"> · we choose</span></button>
        {j.choices.map((c) => <button key={c.provider} role="menuitemradio" aria-checked={cur?.provider === c.provider} onClick={() => { setOpen(false); onPick(c.provider); }}>
          {cur?.provider === c.provider ? "✓ " : ""}{c.name}<span className="dim"> · {c.usd === 0 ? "free" : money(c.usd)}{pct(c.works)}</span></button>)}
      </span>}
    </span>
  );
}
