import { Shell } from "@/components/shell";
import { HostedPage } from "@/components/abm-flow/lp";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><HostedPage id={id} /></Shell>;
}
