import { Shell } from "@/components/shell";
import { ResultsView } from "@/components/lp-insights";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><ResultsView id={id} /></Shell>;
}
