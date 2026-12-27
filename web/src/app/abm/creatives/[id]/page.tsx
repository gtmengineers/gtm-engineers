import { Shell } from "@/components/shell";
import { AbmCreativePage } from "@/components/abm-flow/ads";

// A creative's page: a stage or 1:1 creative from the cards, or a 1:1 ad design.
export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><AbmCreativePage id={id} /></Shell>;
}
