import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AbmPlay } from "@/components/abm-flow/play";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense><AbmPlay id={id} tab="steps" /></Suspense></Shell>;
}
