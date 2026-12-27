"use client";
// The wallet in the app, in dollars (the OpenRouter model).
// - useCharge(): every paid action asks the server to hold its usual cost before it runs. Not enough = it doesn't run.
// - <OutOfCredits />: the one banner that says so (mounted once in the shell).
// - <CreditTag />: "about $0.02" beside an action.
// - <UsageBar />: this month's spend and the wallet, per agent.
import { useEffect, useState, useSyncExternalStore } from "react";
import { Icon } from "./icons";
import { AskForMore } from "./budget-ask";
import { cents } from "@/lib/money";
import { walletOn } from "@/lib/mode";

import { getOut, LIVE, NOT_ENOUGH, refreshCredits, setOut, subscribe, useCredits, useLocked, type Me } from "@/lib/credits-store";
export { refreshCredits, useCredits, useLocked };
export type { Me };

/** A locked module's screen: a lock, one line, and Request access (lands in Admin › Requests). */
export function Locked({ module, name, staff }: { module: string; name: string; staff?: boolean }) {
  const [st, setSt] = useState<"" | "busy" | "asked" | "err">("");
  const ask = async () => {
    setSt("busy");
    const r = await fetch("/api/modules/request", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ module }) }).catch(() => null);
    if (r?.ok && (await r.json().catch(() => ({}))).status === "unlocked") { location.reload(); return; }
    setSt(r?.ok ? "asked" : "err");
  };
  return (
    <div className="empty" style={{ marginTop: 64 }}>
      <span className="emicon"><Icon name="lock" size={20} /></span>
      <b>{name} is locked</b>
      <span className="dim small">{st === "asked" ? "Asked · Your GTM Engineers contact will unlock it" : st === "err" ? "Couldn't send that. Try again." : "Ask your GTM Engineers contact to unlock it"}</span>
      <div className="row" style={{ marginTop: 8, gap: 8, justifyContent: "center" }}>
        {st !== "asked" && <button className="btn primary" disabled={st === "busy"} onClick={ask}>{st === "busy" ? "Sending…" : "Request access"}</button>}
        {staff && <a className="btn" href="/admin/companies">Unlock in Admin</a>}
      </div>
    </div>
  );
}

export type ChargeResult = { ok: true; id?: string; credits: number } | { ok: false; out: boolean; message: string };

/** Ask for credits before an action. `settle: false` holds them; call settleCharge/refundCharge when it finishes. */
export async function charge(actionKey: string, opts: { units?: number; ref?: string; settle?: boolean } = {}): Promise<ChargeResult> {
  try {
    const r = await fetch("/api/credits/charge", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ action_key: actionKey, units: opts.units ?? 1, ref: opts.ref ?? "", settle: opts.settle ?? true }) });
    const j = await r.json().catch(() => ({}));
    if (r.status === 402) { setOut(j.error || NOT_ENOUGH); return { ok: false, out: true, message: getOut() }; }
    if (!r.ok) {
      // In the demo a missing server never blocks the product; live, an unknown answer means don't run.
      if (!LIVE) return { ok: true, credits: 0 };
      return { ok: false, out: false, message: j.error || (walletOn() ? "Couldn't check your wallet. Try again." : "Couldn't check your budget. Try again.") };
    }
    void refreshCredits();
    return { ok: true, id: j.id, credits: j.credits };
  } catch {
    return LIVE ? { ok: false, out: false, message: (walletOn() ? "Couldn't check your wallet. Try again." : "Couldn't check your budget. Try again.") } : { ok: true, credits: 0 };
  }
}
/** Put up the out-of-credits banner when the server refused something on its own (e.g. a Search job). */
export function showOutOfCredits(message?: string) { setOut(message || NOT_ENOUGH); }
export async function settleCharge(id?: string) { if (id) await fetch("/api/credits/settle", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id }) }).catch(() => {}); void refreshCredits(); }
export async function refundCharge(id?: string) { if (id) await fetch("/api/credits/refund", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id }) }).catch(() => {}); void refreshCredits(); }

/** Hook form, for components: `const charge = useCharge(); if (!(await charge("search.brief")).ok) return;` */
export function useCharge() { return charge; }

/** Runs `run` only if the credits are there; gives them back if `run` throws. */
export async function withCredits<T>(actionKey: string, run: () => T | Promise<T>, opts: { units?: number; ref?: string } = {}): Promise<T | undefined> {
  const c = await charge(actionKey, { ...opts, settle: false });
  if (!c.ok) return undefined;
  try { const out = await run(); await settleCharge(c.id); return out; } catch (e) { await refundCharge(c.id); throw e; }
}

/** The one out-of-credits banner. Mounted once in the shell. */
export function OutOfCredits() {
  const msg = useSyncExternalStore(subscribe, getOut, () => "");
  if (!msg) return null;
  const close = () => setOut("");
  // A named budget stopped it: say when it resets, offer the other budget, or ask for more.
  if (/ is used up for | is paused, so this didn't run/.test(msg)) return (
    <div className="ocbanner" role="alert">
      <Icon name="wallet" size={16} />
      <AskForMore onDone={close} fallback={msg} />
      <button className="btn ghost small" onClick={close}>Close</button>
    </div>
  );
  return (
    <div className="ocbanner" role="alert">
      <Icon name="wallet" size={16} />
      <span className="grow">{msg}</span>
      {walletOn() && /Add money/.test(msg) && <a className="btn small primary" href="/settings/plan?view=budgets&add=1" onClick={close}>Add money</a>}
      <button className="btn ghost small" onClick={close}>Close</button>
    </div>
  );
}

/** "about $0.02" beside an action: the usual cost at cost; the real cost is what the run takes. */
export function CreditTag({ action, units = 1 }: { action: string; units?: number }) {
  const m = useCredits();
  const p = m?.prices?.[action];
  if (p === undefined) return null;
  const n = p * units;
  return <span className="crtag" title="Usual cost · you pay what it really costs, nothing when nothing is found">{n === 0 ? "free" : cents(n)}</span>;
}

const NAMES: Record<string, string> = { search: "Search & AI", social: "LinkedIn", newsletter: "Newsletter", outbound: "Outbound", creatives: "Creatives", competitors: "Competitors", workspace: "Getting started", swipe: "Swipe files", brain: "Knowledge" };

/** This month's spend, the wallet, and each agent's share. */
export function UsageBar() {
  const m = useCredits();
  if (!m) return <div className="usage"><div className="small dim">Loading usage…</div></div>;
  const used = m.used ?? 0, bal = m.balance ?? 0;
  const pct = used + bal > 0 ? Math.round((used / (used + bal)) * 100) : 0;
  const low = !!m.low;
  return (
    <div className="usage">
      <div className="spread"><b className="small">{cents(used)} spent this month</b>{walletOn() && <span className={`small ${low || m.out ? "warn" : "dim"}`}>{cents(bal)} in your wallet</span>}</div>
      {walletOn() && <div className="usagebar"><i style={{ width: `${pct}%` }} className={low ? "warn" : ""} /></div>}
      {/* One column per agent, tallest = 100%. */}
      {m.agents.length > 0 && (() => { const top = Math.max(1, ...m.agents.map((a) => a.pct)); return (
        <div className="ucols" role="img" aria-label={`This month by agent: ${m.agents.map((a) => `${NAMES[a.agent] ?? a.agent} ${cents(a.used ?? 0)}`).join(", ")}`}>
          {m.agents.map((a) => <div key={a.agent} className="ucol" title={`${NAMES[a.agent] ?? a.agent}: ${cents(a.used ?? 0)} this month`}>
            <span className="ucolpct">{cents(a.used ?? 0)}</span>
            <div className="ucolbar"><i className={a.pct ? "" : "zero"} style={{ height: `${Math.max(2, Math.round((a.pct / top) * 100))}%` }} /></div>
            <span className="ucolname">{NAMES[a.agent] ?? a.agent}</span>
          </div>)}
        </div>); })()}
      {!walletOn() ? null : m.out ? <span className="small warn">Your wallet is empty · <a href="/settings/plan?view=budgets&add=1">Add money</a></span>
        : low ? <span className="small warn">Running low · <a href="/settings/plan?view=budgets&add=1">Add money</a></span> : null}
    </div>
  );
}

/** A slim line wherever it helps (Home), only once usage passes the alert level. */
export function LowCreditsNotice() {
  const m = useCredits();
  if (!m || (!m.low && !m.out) || !walletOn()) return null;
  return <div className="lownotice small" role="status"><Icon name="wallet" size={14} />{m.out ? "Your wallet is empty" : `${cents(m.balance ?? 0)} left in your wallet`} · <a href="/settings/plan?view=budgets&add=1">Add money</a></div>;
}


/** Credits used by day (30 days), week (12 weeks) or month (12 months). Numbers only for companies that see them. */
export function UsageByDay() {
  const [by, setBy] = useState<"day" | "week" | "month">("day");
  const [d, setD] = useState<{ total?: number; days: { d: string; pct: number; credits?: number }[] } | null>(null);
  useEffect(() => { fetch(`/api/credits/daily?by=${by}`, { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then(setD).catch(() => {}); }, [by]);
  if (!d) return null;
  const fmt = (s: string) => new Date(s).toLocaleDateString("en-US", by === "month" ? { month: "short", year: "2-digit" } : { day: "numeric", month: "short" });
  const span = by === "day" ? "Last 30 days" : by === "week" ? "Last 12 weeks" : "Last 12 months";
  return (
    <div className="usage tb-usage">
      <div className="spread"><span className="row" style={{ gap: 8 }}><b className="small">Usage</b><span className="chips">{(["day", "week", "month"] as const).map((k) => <button key={k} className={by === k ? "on" : ""} onClick={() => setBy(k)}>{k === "day" ? "By day" : k === "week" ? "By week" : "By month"}</button>)}</span></span><span className="small dim">{span}{d.total !== undefined ? ` · ${cents(d.total)}` : ""}</span></div>
      <div className="tb-bars" role="img" aria-label={`Spend, ${span.toLowerCase()}`}>{d.days.map((x) => <i key={x.d} className={x.pct ? "" : "zero"} style={{ height: `${Math.max(2, x.pct)}%` }} title={`${by === "week" ? "Week of " : ""}${fmt(x.d)} · ${cents(x.credits ?? 0)}`} />)}</div>
      <div className="spread tiny dim"><span>{fmt(d.days[0]!.d)}</span><span>{by === "day" ? "Today" : by === "week" ? "This week" : "This month"}</span></div>
    </div>
  );
}
