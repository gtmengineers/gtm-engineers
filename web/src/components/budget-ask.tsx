"use client";
// "Ask for more": the out-of-credits banner shows it when a named budget stopped a run. Kept apart from
// components/budgets.tsx so the banner (components/credits.tsx, loaded everywhere) doesn't pull in the shell.
import { useEffect, useState } from "react";

export const usd = (n: number) => `$${n.toLocaleString("en-US", { minimumFractionDigits: n % 1 ? 2 : 0, maximumFractionDigits: 2 })}`;
export async function post(body: object) {
  const r = await fetch("/api/budgets", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {}; if (!r?.ok) throw new Error(j.error ?? "That didn't work · try again"); return j;
}

/** When a run was stopped by a used-up budget: say which and when it resets, offer the other budget, or ask for more. */
export function AskForMore({ onDone, fallback = "" }: { onDone: () => void; fallback?: string }) {
  const [r, setR] = useState<{ budget: { id: string; name: string; limitUsd: number | null }; alternatives: { id: string; name: string; leftUsd: number | null }[]; area: string; resets: string; paused?: boolean } | null>(null);
  const [amount, setAmount] = useState(""); const [why, setWhy] = useState(""); const [sent, setSent] = useState(""); const [err, setErr] = useState("");
  useEffect(() => { fetch("/api/budgets?refused=1", { cache: "no-store" }).then((x) => x.json()).then((j) => { if (j.refused) { setR(j.refused); setAmount(String(Math.max(20, Math.round((j.refused.budget.limitUsd ?? 100) * 0.2)))); } }).catch(() => {}); }, []);
  if (!r) return <span className="grow">{fallback}</span>;
  if (sent) return <span className="small">{sent}</span>;
  return (
    <span className="col bud-ask" style={{ gap: 8, flex: 1, minWidth: 0 }}>
      <span className="small">{r.paused ? fallback : <><b>{r.budget.name} is used up for this month.</b> It resets {r.resets}. Runs already going finish as usual.</>}</span>
      <span className="row" style={{ gap: 8, flexWrap: "wrap", alignItems: "center" }}>
        {!r.paused && <><span className="row small" style={{ gap: 4 }}>$<input className="input" style={{ width: 64 }} inputMode="decimal" aria-label="How much more" value={amount} onChange={(e) => setAmount(e.target.value.replace(/[^0-9.]/g, ""))} /></span>
        <input className="input" style={{ flex: 1, minWidth: 140 }} aria-label="Why" placeholder="Why (optional)" value={why} onChange={(e) => setWhy(e.target.value)} />
        <button className="btn small primary" disabled={!Number(amount)} onClick={async () => { try { await post({ action: "ask", budget_id: r.budget.id, amount: Number(amount), why }); setSent("Asked. You'll see it here when it's approved."); } catch (e) { setErr((e as Error).message); } }}>Ask for {usd(Number(amount) || 0)}</button></>}
        {r.alternatives[0] && <button className="btn small" onClick={async () => { try { await post({ action: "pay_from", area: r.area, budget_id: r.alternatives[0]!.id }); onDone(); } catch (e) { setErr((e as Error).message); } }}>Use {r.alternatives[0].name} instead</button>}
      </span>
      {err && <span className="tiny" style={{ color: "var(--er)" }}>{err}</span>}
    </span>
  );
}
