import { Shell } from "@/components/shell";
import { AbmPerson } from "@/components/abm-flow/phase2";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><AbmPerson id={id} /></Shell>;
}
