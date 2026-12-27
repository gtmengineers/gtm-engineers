"use client";
// The ABM sample company as a thin pill, not a banner on every ABM page. "Start my own" goes back to an empty ABM.
// Used by the table title and, for the top bar, by the shell.
import { isLive } from "@/lib/mode";
import { flow, useAbmFlow } from "@/lib/abm-flow-store";

export function AbmSamplePill({ short }: { short?: boolean }) {
  const s = useAbmFlow();
  if (isLive() || !s.sample) return null;
  return (
    <span className="abmsample" title="A made-up company with ABM running, to look around · nothing here is yours">
      {short ? "Sample" : "Sample company, nothing here is yours"}
      <button type="button" onClick={() => { flow.zero(); location.assign("/abm"); }}>Start my own</button>
    </span>
  );
}
