// Outbound › Home, laid out like ABM's Home. Until setup is done it shows the setup checklist.
import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { OutboundLanding } from "@/components/outbound-home";

export default function Outbound() {
  return <Shell><Suspense><OutboundLanding /></Suspense></Shell>;
}
