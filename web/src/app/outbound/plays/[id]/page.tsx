import { redirect } from "next/navigation";
import { Shell } from "@/components/shell";
import { PlayView } from "@/components/outbound-plays";

// One Outbound play. Older account plays (ids "ap_…") live on ABM's canvas: their links open the play there.
export default async function Play({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  if (id.startsWith("ap_")) redirect(`/abm/plays/play-${id}`);
  return <Shell><PlayView playId={id} /></Shell>;
}
