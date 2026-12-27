// A new table with a source ready. ?source=file, crm, google, maps, heyreach…; no source is a blank table.
import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { NewTableFrom } from "@/components/outbound-landing";

export default async function Page({ searchParams }: { searchParams: Promise<{ source?: string }> }) {
  const { source } = await searchParams;
  return <Shell><Suspense><NewTableFrom source={source ?? "blank"} /></Suspense></Shell>;
}
