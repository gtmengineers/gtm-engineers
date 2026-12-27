import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { RecordView } from "@/components/outbound-pages";
import { AccountPage } from "@/components/abm-account";

// One company in Outbound: its people first and "Send people to a play". The account view with ABM's parts
// (buying group, 1:1 program, add to ABM) opens from the ⋯ menu (?view=abm).
export default async function Account({ params, searchParams }: { params: Promise<{ id: string }>; searchParams: Promise<{ view?: string }> }) {
  const { id } = await params; const { view } = await searchParams;
  if (view === "abm") return <Shell><Suspense><AccountPage id={id} /></Suspense></Shell>;
  return <Shell><RecordView id={id} kind="company" /></Shell>;
}
