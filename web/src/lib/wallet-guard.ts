"use client";
// A paid button the wallet can't cover is offered as "Add money first" (human review). Real companies only: the wallet comes from
// /api/budgets once per page load and again after money is added (the "wallet:changed" event).
import { useSyncExternalStore } from "react";
import { walletOn } from "@/lib/mode";

let usd: number | null = null;
let asked = false;
const subs = new Set<() => void>();
const load = () => {
  asked = true;
  void fetch("/api/budgets", { cache: "no-store" })
    .then((r) => (r.ok ? r.json() : null))
    .then((j) => { usd = typeof j?.wallet?.usd === "number" ? j.wallet.usd : null; subs.forEach((f) => f()); })
    .catch(() => {});
};
if (typeof window !== "undefined") window.addEventListener("wallet:changed", load);

/** First dollar amount in a price ("$5.20", "$1.10 a run"); none for "Included" or "Free". */
export const priceUsd = (price?: string): number | null => {
  const m = price?.match(/\$\s?([\d,]+(?:\.\d+)?)/);
  return m ? Number(m[1]!.replace(/,/g, "")) : null;
};

/** "Add money first · you have $0.04" when `price` is more than the wallet holds, else null. `live` = a real company. */
export function useShortOf(price: string | undefined, live: boolean): string | null {
  const bal = useSyncExternalStore(
    (f) => { subs.add(f); if (!asked && live) load(); return () => { subs.delete(f); }; },
    () => usd,
    () => null,
  );
  const need = priceUsd(price);
  if (!live || !walletOn() || bal === null || need === null || need <= bal) return null;
  return `Add money first · you have $${bal.toFixed(2)}`;
}
