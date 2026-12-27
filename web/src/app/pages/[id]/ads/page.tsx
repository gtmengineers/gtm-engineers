import { Shell } from "@/components/shell";
import { AdsBoard } from "@/components/lp-insights";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><AdsBoard id={id} /></Shell>;
}
