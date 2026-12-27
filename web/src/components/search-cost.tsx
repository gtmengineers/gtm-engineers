"use client";
// "· usually $0.04" on every button that starts paid Search research: small grey text, the range and the
// cap in the hover. One number for every button (lib/search-costs.ts).
import { costLine, type SearchCostKind } from "@/lib/search-costs";

export function SearchCost({ kind = "brief" }: { kind?: SearchCostKind }) {
  const c = costLine(kind);
  return <span className="crtag" title={c.hover}>{c.text}</span>;
}
