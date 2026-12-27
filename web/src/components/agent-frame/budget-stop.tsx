"use client";
// A monthly budget stopped this work (used up or paused): the words above say which; here are the ways on:
// ask an admin for more (an admin adds it at once), or pay from another budget. Then the work can be tried again.
import { useEffect, useState } from "react";
import { post, usd } from "@/components/budget-ask";
import { t, tx } from "@/lib/i18n";
import { Done, Primary, Warn } from "./ui";

/** A budget's refusal, by its words (crates/engine/src/budgets.rs `is_refusal`). */
export const BUDGET_STOP = / is used up for .*It resets | is paused, so this didn't run/;
type Refused = { budget: { id: string; name: string; limitUsd: number | null }; alternatives: { id: string; name: string }[]; area: string; paused?: boolean };

export function BudgetStop() {
  const [r, setR] = useState<Refused | null>(null);
  const [amount, setAmount] = useState(""); const [busy, setBusy] = useState(false);
  const [admin, setAdmin] = useState(false);
  const [said, setSaid] = useState(""); const [err, setErr] = useState("");
  useEffect(() => {
    let on = true;
    fetch("/api/budgets?refused=1", { cache: "no-store" }).then((x) => x.json()).then((j) => {
      if (!on || !j.refused) return;
      setR(j.refused); setAdmin(!!j.admin); setAmount(String(Math.max(20, Math.round((j.refused.budget.limitUsd ?? 100) * 0.2))));
    }).catch(() => {});
    return () => { on = false; };
  }, []);
  if (said) return <Done>{said}</Done>;
  if (!r || (r.paused && !r.alternatives.length)) return null;
  const n = Number(amount) || 0, other = r.alternatives[0];
  const name = (x: string) => (x === "Everything else" ? t("Everything else") : x);
  const go = async (body: object, done: string) => { setBusy(true); setErr(""); try { await post(body); setSaid(done); } catch (e) { setErr((e as Error).message); } setBusy(false); };
  return (
    <div className="flex flex-col gap-2 pt-1">
      <div className="flex flex-wrap items-center gap-2">
        {!r.paused && <>
          <input aria-label={t("How much more, in dollars")} inputMode="decimal" value={amount} onChange={(e) => setAmount(e.target.value.replace(/[^0-9.]/g, ""))}
            className="h-9 w-20 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary tabular-nums outline-none ring-1 ring-inset ring-border-button-default focus:ring-2 focus:ring-border-focus-ring" />
          {admin ? <Primary compact label={t("Add {value1} this month", { value1: usd(n) })} disabled={busy || !n} onClick={() => void go({ action: "give", budget_id: r.budget.id, amount: n }, t("Added {value1} to {value2} for this month. Try again.", { value1: usd(n), value2: name(r.budget.name) }))} />
            : <Primary compact label={t("Ask for {value1}", { value1: usd(n) })} disabled={busy || !n} onClick={() => void go({ action: "ask", budget_id: r.budget.id, amount: n, why: "" }, t("Asked for {value1} more. Try again once an admin approves it.", { value1: usd(n) }))} />}
        </>}
        {other && <Primary compact variant="secondary" label={t("Use {value1} instead", { value1: name(other.name) })} disabled={busy} onClick={() => void go({ action: "pay_from", area: r.area, budget_id: other.id }, t("{value1} pays for this now. Try again.", { value1: name(other.name) }))} />}
      </div>
      {err && <Warn>{tx(err)}</Warn>}
    </div>
  );
}
