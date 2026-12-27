// Base vs a version side by side: /pages/<id>/compare?v=<version>&a=<other, default Base>.
import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { LpCompare } from "@/components/lp-editor/compare";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense><LpCompare id={id} /></Suspense></Shell>;
}
