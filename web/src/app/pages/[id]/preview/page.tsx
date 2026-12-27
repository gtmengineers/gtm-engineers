import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { PreviewAs } from "@/components/lp-pages/preview";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense><PreviewAs id={id} /></Suspense></Shell>;
}
