import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { OutboundSettings } from "@/components/outbound-pages";

export default function SettingsPage() {
  return <Shell><Suspense><OutboundSettings /></Suspense></Shell>;
}
