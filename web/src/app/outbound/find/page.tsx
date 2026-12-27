// Tables are listed on Home; "Accounts that fit" (?tab=accounts) stays here.
import { Suspense } from "react";
import { redirect } from "next/navigation";
import { Shell } from "@/components/shell";
import { OutboundFind } from "@/components/outbound-landing";

export default async function FindPage({ searchParams }: { searchParams: Promise<{ tab?: string }> }) {
  const { tab } = await searchParams;
  if (tab !== "accounts") redirect("/outbound");
  return <Shell><Suspense><OutboundFind /></Suspense></Shell>;
}
