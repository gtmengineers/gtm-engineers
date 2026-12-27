"use client";
import { t, msg, tx } from "@/lib/i18n";

// Add money in the agent frame: the same wallet top-up as Settings › Plan & usage (POST
// /api/wallet/topup, Dodo checkout, the payment fee on its own line), opened in place instead of a full page load.
// Anything can open it with openAddMoney(); one AddMoneyHost in the frame shows it.
import { useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Drawer, DrawerBody, DrawerFooter, DrawerHeader } from "@/components/agent-ui/base/drawer/drawer";
import { cx } from "@/components/agent-ui/utils/cx";
import { useFrame } from "@/components/agent-ui/kit";
import { refreshCredits } from "./support";
import { feeFor } from "./support";
import { isLive, walletOn } from "@/lib/mode";
import { money } from "@/lib/money";
import { Primary } from "./ui";

import { live as callLive } from "./live";
const EVENT = "agent:add-money";   // lib/store/act.ts addMoney sends the same event
export const openAddMoney = () => { if (typeof window !== "undefined") window.dispatchEvent(new Event(EVENT)); };

/** The Add money button: price-free, opens the panel here. */
export function AddMoneyButton({ variant = "primary" }: { variant?: "primary" | "secondary" }) {
  if (!walletOn()) return null;
  return <Primary label={t("Add money")} variant={variant} onClick={openAddMoney} />;
}

type Wallet = { usd: number; min: number; payments: boolean; canPay: boolean };
const AMOUNTS = [49, 99, 250, 500];

/** `preview` (Phase A states only): open at once on the live layout with a made-up wallet; "off" = payments not on. */
export function AddMoneyHost({ preview }: { preview?: "pay" | "off" } = {}) {
  return walletOn() || preview ? <AddMoneyHostOn preview={preview} /> : null;
}
function AddMoneyHostOn({ preview }: { preview?: "pay" | "off" }) {
  const [open, setOpen] = useState(!!preview);
  const { openSettings } = useFrame();
  const [w, setW] = useState<Wallet | null>(preview ? { usd: 0.04, min: 49, payments: preview === "pay", canPay: true } : null);
  const live = isLive() || !!preview;
  const [amount, setAmount] = useState(AMOUNTS[0]!);
  const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  useEffect(() => { const on = () => setOpen(true); window.addEventListener(EVENT, on); return () => window.removeEventListener(EVENT, on); }, []);
  useEffect(() => {
    if (!open || !isLive() || preview) return;
    setErr("");
    callLive("search.live.wallet", {}).then(({ body: j }) => { if (j && typeof j.usd === "number") setW(j); }).catch(() => setErr(t("Couldn't load your wallet. Try again.")));
  }, [open, preview]);
  const f = feeFor(amount);
  const pay = async () => {
    if (preview) return;
    setBusy(true); setErr("");
    try {
      const r = await callLive("search.live.topup", { amount });
      const j = r.body ?? {};
      if (!r.ok) throw new Error(j.error ?? msg("That didn't work · try again"));
      if (/^https?:/.test(j.url)) { location.href = j.url; return; }
      void refreshCredits(); setOpen(false);
    } catch (e) { setErr((e as Error).message); }
    setBusy(false);
  };
  return (
    <Drawer isOpen={open} onOpenChange={(o) => !o && setOpen(false)} size="sm" aria-label={t("Add money")}>
      <DrawerHeader title={t("Add money")} description={live ? (w ? t("{value1} in your wallet", { value1: money(w.usd) }) : " ") : t("The demo spends nothing")} />
      <DrawerBody className="flex flex-col gap-4">
        {!live ? <p className="text-body-regular text-text-secondary">{t("On your workspace this adds money to your wallet. Everything you run is charged at what each provider charges, with no markup.")}</p> : <>
          <div className="flex flex-wrap gap-2" role="radiogroup" aria-label={t("Amount")}>
            {AMOUNTS.map((a) => (
              <button key={a} type="button" role="radio" aria-checked={amount === a} onClick={() => setAmount(a)}
                className={cx("h-10 min-w-20 rounded-xl px-3 text-body-medium ring-1 ring-inset", amount === a ? "bg-accent-500/12 text-accent-600 ring-accent-500/30" : "bg-background-primary-default text-text-primary ring-border-button-default hover:bg-background-primary-hover")}>{money(a)}</button>
            ))}
          </div>
          <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3 py-1 text-body-regular">
            <div className="flex min-h-9 items-center justify-between"><span className="text-text-secondary">{t("To your wallet")}</span><span className="tabular-nums text-text-primary">{money(amount)}</span></div>
            <div className="flex min-h-9 items-center justify-between" title={t("What the card processor charges: 4% + $0.40. We keep none of it.")}><span className="text-text-tertiary">{t("Payment fee")}</span><span className="tabular-nums text-text-tertiary">{money(f.fee)}</span></div>
            <div className="flex min-h-9 items-center justify-between"><span className="text-body-medium text-text-primary">{t("You pay")}</span><span className="text-body-medium tabular-nums text-text-primary">{money(f.total)}</span></div>
          </div>
          <p className="text-body-2-regular text-text-tertiary">{t("No markup on anything you run. Auto top-up and other amounts are in")} <button type="button" className="font-medium text-accent-600 hover:underline" onClick={() => { setOpen(false); openSettings("wallet"); }}>{t("Wallet & budgets")}</button>.</p>
          {w && !w.payments && <p className="text-body-2-regular bg-background-secondary-default text-text-secondary rounded-xl px-3 py-2">{t("Payments open soon. Ask your admin to add money.")}</p>}
          {err && <p className="text-body-2-regular text-text-secondary" role="alert">{tx(err)}</p>}
        </>}
      </DrawerBody>
      <DrawerFooter>
        <Button variant="secondary" onClick={() => setOpen(false)}>{live ? t("Cancel") : t("Close")}</Button>
        {live && <Button onClick={pay} disabled={busy || !w?.canPay || !w.payments}>{busy ? t("Opening…") : t("Pay {value1}", { value1: money(f.total) })}</Button>}
      </DrawerFooter>
    </Drawer>
  );
}
