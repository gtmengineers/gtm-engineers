"use client";
// Which providers a run took, shown as a chain: "Serpstat · related searches · refused (out of capacity) · $0
// → AnyAPI · 10 related searches · $0.00085". Used by History, a More tools result and Recommendations' plan line.
import type { SourceStep } from "@/lib/types";
import { money } from "@/lib/money";

const OUT: Record<SourceStep["outcome"], string> = { answered: "", refused: "refused", nothing: "found nothing", error: "didn't answer" };

export function stepText(s: SourceStep): string {
  const what = s.outcome === "answered" && s.rows ? `${s.rows.toLocaleString("en-US")} ${s.what}` : s.what;
  const out = s.outcome === "refused" ? `refused${s.reason ? ` (${s.reason})` : " (out of capacity)"}` : OUT[s.outcome];
  return [s.provider, what, out, `${s.calls > 1 ? `${s.calls} calls · ` : ""}${money(s.usd)}`].filter(Boolean).join(" · ");
}

/** The chain, one line per provider step. */
export function SourceChain({ steps }: { steps: SourceStep[] }) {
  if (!steps.length) return null;
  return (
    <ol className="src-chain">
      {steps.map((s, i) => <li key={i} className={`src-${s.outcome}`}><span className="src-dot" aria-hidden />{stepText(s)}</li>)}
    </ol>
  );
}

/** Short form for a column: who answered, and who refused before. */
export function answeredBy(steps: SourceStep[]): { answered: string; refused: string } {
  const a = [...new Set(steps.filter((s) => s.outcome === "answered").map((s) => s.provider))];
  const r = [...new Set(steps.filter((s) => s.outcome === "refused").map((s) => s.provider))];
  return { answered: a.length > 2 ? `${a.slice(0, 2).join(", ")} +${a.length - 2}` : a.join(", "), refused: r.join(", ") };
}
