// One list plan.
import { Shell } from "@/components/shell";
import { PlanView } from "@/components/outbound-plan";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><PlanView id={id} /></Shell>;
}
