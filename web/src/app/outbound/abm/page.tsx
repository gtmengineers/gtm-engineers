import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmSection } from "@/components/abm-section";

// Outbound › ABM: the tiered target accounts, what moved this week, and the 1:1 programs in flight.
export default function AbmPage() {
  return <Shell><Suspense><AbmSection /></Suspense></Shell>;
}
