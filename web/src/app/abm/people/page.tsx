import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmTable } from "@/components/abm-table";
import { AbmPeople } from "@/components/abm-flow/more";

// The buying groups as a table; ?show=missing (Overview › Complete buying committees) opens the missing roles with a
// Find button each.
export default async function Page({ searchParams }: { searchParams: Promise<{ show?: string }> }) {
  const { show } = await searchParams;
  return <Shell>{show === "missing" ? <AbmPeople /> : <Suspense><AbmTable kind="people" /></Suspense>}</Shell>;
}
