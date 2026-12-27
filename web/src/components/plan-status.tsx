"use client";
// The keyword plan's state in words, the same on Search's Overview and Recommendations: when it failed, say
// why with the one button that fixes it (add money, or try again), never "Finding ideas".
import Link from "next/link";
import { act, useStore } from "@/lib/store";
import { walletOn } from "@/lib/mode";

export const isWalletError = (e?: string) => walletOn() && !!e && /wallet|credit|not enough|insufficient|402/i.test(e);

export function PlanFixButtons({ small }: { small?: boolean }) {
  const s = useStore(); const wallet = isWalletError(s.planError);
  return <>
    {wallet && <Link className={`btn primary ${small ? "small" : ""}`} href="/settings/plan?add=1">Add money</Link>}
    <button className={`btn ${wallet ? "" : "primary"} ${small ? "small" : ""}`} onClick={() => act.findKeywordIdeas()}>{s.planError ? "Try again" : "Run the keyword plan"}</button>
  </>;
}

/** One line: why the plan didn't run. */
export const planFailLine = (e?: string) => isWalletError(e) ? "Your keyword plan didn't run: your wallet is empty. Add money, then try again." : `Your keyword plan didn't run: ${e ?? "something went wrong"}.`;
