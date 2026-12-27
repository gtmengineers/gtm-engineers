"use client";
// The wallet (the mock agreed 20 Nov): the balance with Add money, the Add money panel (amount, the payment fee
// as its own line, auto top-up) and History (every charge and top-up, like OpenRouter's Activity). Web only: the phone
// app shows the balance read-only and never offers to buy.
import { useCallback, useEffect, useState } from "react";
import { useRouter, useSearchParams } from "next/navigation";
import { Drawer } from "@/components/shell";
import { Icon } from "@/components/icons";
import { Empty, ErrorLine } from "@/components/ui";
import { refreshCredits } from "@/components/credits";
import { money } from "@/lib/money";
import { walletOn } from "@/lib/mode";
import { everyVisible } from "@/lib/poll";
import { answeredBy, SourceChain } from "@/components/sources";
import type { SourceStep } from "@/lib/types";
import { Fragment } from "react";

type Wallet = { usd: number; spentUsd: number; auto: { on: boolean; belowUsd: number; addUsd: number; card: string; saved: boolean }; min: number; payments: boolean; canPay: boolean };
const AMOUNTS = [49, 99, 250, 500];
/** Same sum as lib/server/wallet.ts topupFee: Dodo's 4% + $0.40 (+0.5% on a saved card), passed on. */
export const feeFor = (amount: number, auto = false) => { const total = Math.ceil(((amount + 0.4) / (1 - (0.04 + (auto ? 0.005 : 0)))) * 100 - 1e-9) / 100; return { fee: Math.round((total - amount) * 100) / 100, total }; };

async function post(body: object) {
  const r = await fetch("/api/wallet/topup", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = r ? await r.json().catch(() => ({})) : {}; if (!r?.ok) throw new Error(j.error ?? "That didn't work · try again"); return j;
}

export function useWallet() {
  const [w, setW] = useState<Wallet | null>(null);
  const load = useCallback(() => fetch("/api/wallet/topup", { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j && typeof j.usd === "number") setW(j); }).catch(() => {}), []);
  useEffect(() => { void load(); }, [load]);
  return { w, load };
}

/** The balance, this month's spend, auto top-up's state and Add money. ?add=1 opens the panel. */
export function WalletCard() {
  return walletOn() ? <WalletCardOn /> : null;
}
function WalletCardOn() {
  const { w, load } = useWallet();
  const sp = useSearchParams(); const router = useRouter();
  const [open, setOpen] = useState(false);
  useEffect(() => { if (sp.get("add") && w?.canPay) setOpen(true); }, [sp, w?.canPay]);
  if (!w) return <div className="bud-wallet" style={{ minHeight: 76 }} aria-busy="true" />;
  const close = () => { setOpen(false); if (sp.get("add")) { const u = new URL(location.href); u.searchParams.delete("add"); router.replace(u.pathname + u.search); } };
  return (
    <div className="bud-wallet">
      <div className="col" style={{ gap: 2 }}>
        <span className="bud-big">{money(w.usd)}</span>
        <span className="small dim">In your wallet · {money(w.spentUsd)} spent this month · {w.auto.on ? `Auto top-up: ${money(w.auto.addUsd)} below ${money(w.auto.belowUsd)}` : "Auto top-up off"}</span>
      </div>
      {w.canPay && <button className="btn primary" onClick={() => setOpen(true)}><Icon name="plus" size={14} />Add money</button>}
      {open && <AddMoney w={w} onClose={close} onDone={() => { void load(); void refreshCredits(); close(); }} />}
    </div>
  );
}

function AddMoney({ w, onClose, onDone }: { w: Wallet; onClose: () => void; onDone: () => void }) {
  const [amount, setAmount] = useState(AMOUNTS[0]!); const [other, setOther] = useState(""); const [useOther, setUseOther] = useState(false);
  const [auto, setAuto] = useState(w.auto.on); const [below, setBelow] = useState(String(w.auto.belowUsd)); const [add, setAdd] = useState(String(w.auto.addUsd));
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const amt = useOther ? Number(other) || 0 : amount;
  const ok = amt >= w.min;
  const f = feeFor(amt);
  const pay = async () => {
    setBusy(true); setErr("");
    try {
      // Auto top-up first (it may need the card saved on its own page), then the payment.
      if (auto !== w.auto.on || Number(below) !== w.auto.belowUsd || Number(add) !== w.auto.addUsd) {
        const a = await post({ action: "auto", on: auto, below: Number(below), add: Number(add) });
        if (a.url && !ok) { location.href = a.url; return; }
      }
      if (!ok) { onDone(); return; }
      const r = await post({ action: "add", amount: amt });
      if (/^https?:/.test(r.url)) { location.href = r.url; return; }
      onDone();
    } catch (e) { setErr((e as Error).message); setBusy(false); }
  };
  return (
    <Drawer onClose={onClose}>
      <div className="spread"><b>Add money</b><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
      <div className="col" style={{ gap: 6 }}>
        <span className="small dim">Amount for your wallet</span>
        <div className="wal-amts">
          {AMOUNTS.map((a) => <button key={a} className={!useOther && amount === a ? "on" : ""} onClick={() => { setUseOther(false); setAmount(a); }}>{money(a)}</button>)}
          <button className={useOther ? "on" : ""} onClick={() => setUseOther(true)}>Other</button>
        </div>
        {useOther && <span className="row small" style={{ gap: 4 }}>$<input className="input" autoFocus inputMode="decimal" style={{ width: 120 }} aria-label="Amount" placeholder={String(w.min)} value={other} onChange={(e) => setOther(e.target.value.replace(/[^0-9.]/g, ""))} /><span className="tiny dim">{w.min} or more</span></span>}
      </div>
      {ok && <div className="wal-bill">
        <div><span>To your wallet</span><span>{money(amt)}</span></div>
        <div className="dim"><span title="What the card processor charges: 4% + $0.40. We keep none of it.">Payment fee</span><span>{money(f.fee)}</span></div>
        <div className="tot"><span>You pay</span><span>{money(f.total)}</span></div>
      </div>}
      <span className="tiny dim">No markup on anything you run: you pay what each provider charges. Sales tax, where it applies, is added at checkout.</span>
      <div className="col" style={{ gap: 6 }}>
        <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={auto} onChange={(e) => setAuto(e.target.checked)} />Auto top-up{w.auto.card ? <span className="tiny dim">· {w.auto.card}</span> : null}</label>
        {auto && <span className="row small" style={{ gap: 6, flexWrap: "wrap" }}>When the wallet falls below $<input className="input" inputMode="decimal" style={{ width: 70 }} aria-label="Below" value={below} onChange={(e) => setBelow(e.target.value.replace(/[^0-9.]/g, ""))} />, add $<input className="input" inputMode="decimal" style={{ width: 70 }} aria-label="Add" value={add} onChange={(e) => setAdd(e.target.value.replace(/[^0-9.]/g, ""))} />
          <span className="tiny dim">({money(feeFor(Number(add) || 0, true).total)} with the fee{w.auto.saved ? "" : "; you save a card once"})</span></span>}
      </div>
      {!w.payments && <span className="tiny" style={{ color: "var(--wa, #b4530a)" }}>Payments aren&apos;t switched on yet</span>}
      {err && <ErrorLine>{err}</ErrorLine>}
      <div className="row" style={{ gap: 8, justifyContent: "flex-end", marginTop: "auto" }}>
        <button className="btn ghost" onClick={onClose}>Cancel</button>
        <button className="btn primary" disabled={busy || (!ok && auto === w.auto.on) || (useOther && !!other && !ok)} onClick={pay}>{busy ? "Opening…" : ok ? `Pay ${money(f.total)}` : "Save auto top-up"}</button>
      </div>
    </Drawer>
  );
}

type Row = { steps?: SourceStep[]; id: string; at: string; kind: "charge" | "topup" | "gift"; who: string; what: string; note: string; provider: string | null; budget: string | null; usd: number; paidUsd?: number; status: string };

/** Every charge and top-up, newest first. ?paid=<id> (back from the payment page) says it arrived. */
export function WalletHistory() {
  const [rows, setRows] = useState<Row[] | null>(null); const [more, setMore] = useState<string | null>(null); const [err, setErr] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const sp = useSearchParams(); const paid = sp.get("paid");
  const load = useCallback(async (before?: string) => {
    try {
      const j = await fetch(`/api/credits/history${before ? `?before=${encodeURIComponent(before)}` : ""}`, { cache: "no-store" }).then((r) => r.json());
      if (!Array.isArray(j.rows)) throw new Error(j.error ?? "Couldn't load");
      setRows((x) => before && x ? [...x, ...j.rows] : j.rows); setMore(j.more);
    } catch (e) { setErr((e as Error).message); }
  }, []);
  useEffect(() => { void load(); }, [load]);
  // Back from paying: the webhook may land a moment later.
  useEffect(() => { if (!paid) return; let n = 0; const stop = everyVisible(() => { n++; void load(); void refreshCredits(); if (n > 5) stop(); }, 2000); return stop; }, [paid, load]);
  if (err) return <ErrorLine>{err}</ErrorLine>;
  if (!rows) return <p className="small dim">Loading…</p>;
  const arrived = paid && rows.some((r) => r.id === paid && r.status === "paid");
  const when = (s: string) => new Date(s).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  return (
    <div className="col" style={{ gap: 10 }}>
      {paid && <div className="bud-req"><Icon name={arrived ? "check" : "clock"} size={14} /><span className="grow small">{arrived ? "Money added to your wallet." : "Waiting for the payment to come through…"}</span></div>}
      <div className="spread"><b className="small">Every charge</b><a className="btn small" href="/api/credits/history?csv=1">Download CSV</a></div>
      {rows.length === 0 ? <Empty icon="history" title="Nothing yet" text={walletOn() ? "Every run and every top-up shows here, with what it cost." : "Every run shows here, with what it cost."} /> : (
        <div className="tablewrap"><table className="table">
          <thead><tr><th>When</th><th>Who</th><th>What</th><th>Provider</th><th>Budget</th><th style={{ textAlign: "right" }}>Cost</th></tr></thead>
          <tbody>{rows.map((r) => { const ab = r.steps ? answeredBy(r.steps) : null; const k = `${r.kind}${r.id}`; return <Fragment key={k}><tr className={`${r.kind !== "charge" ? "wal-in" : ""}${r.steps ? " wal-click" : ""}`} onClick={r.steps ? () => setOpen(open === k ? null : k) : undefined} title={r.steps ? "Show every provider it tried" : undefined}>
            <td className="num dim">{when(r.at)}</td>
            <td>{r.who}</td>
            <td><b style={{ fontWeight: r.kind === "charge" ? 400 : 600 }}>{r.what}</b>{r.note ? <span className="dim"> · {r.note}</span> : null}{r.status === "running" ? <span className="dim" title="Held while it runs; the real cost replaces it"> · running</span> : null}</td>
            <td className="dim">{ab ? <>{ab.answered || "—"}{ab.refused && <span className="src-tag" title={`${ab.refused} refused; the next provider answered`}>{ab.refused} refused</span>}</> : r.provider ?? (r.kind === "charge" ? "" : "—")}</td>
            <td className="dim">{r.budget ?? ""}</td>
            <td className="num" style={{ textAlign: "right", color: r.kind !== "charge" && r.usd > 0 ? "var(--ok)" : undefined }}>{r.kind === "charge" ? (r.usd === 0 ? <span className="dim">$0</span> : money(r.usd)) : r.status === "failed" ? <span className="dim">Didn&apos;t go through</span> : <>+{money(r.usd)}{r.paidUsd ? <span className="dim"> (paid {money(r.paidUsd)})</span> : null}</>}</td>
          </tr>{open === k && r.steps && <tr className="wal-steps"><td colSpan={6}><SourceChain steps={r.steps} /></td></tr>}</Fragment>; })}</tbody>
        </table></div>)}
      {more && <button className="btn small" style={{ alignSelf: "center" }} onClick={() => load(more)}>Show older</button>}
    </div>
  );
}
