import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmAccount } from "@/components/abm-flow/account";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense><AbmAccount id={id} /></Suspense></Shell>;
}
