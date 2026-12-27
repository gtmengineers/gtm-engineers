import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { CompanyPages } from "@/components/lp-pages/companies";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense><CompanyPages id={id} /></Suspense></Shell>;
}
