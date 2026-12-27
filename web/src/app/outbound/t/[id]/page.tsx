// One Outbound table. Data: GET /api/outbound/tables/:id/context (Rust; Node's page did this on the server): marks it
// opened, its AI panel thread (a play run's table shares the play's), and the play it came from.
import { useEffect, useState } from "react";
import { notFound, useSearchParams } from "next/navigation";
import { Shell } from "@/components/shell";
import { PipelineTable } from "@/components/outbound-table";
import { ImportedToast } from "@/components/toast";

type Ctx = { id: string; threadId: string; play: { id: string; name: string } | null };

export default function TablePage({ params }: { params: { id: string } }) {
  const { id } = params;
  const sp = useSearchParams();
  const [ctx, setCtx] = useState<Ctx | null | undefined>(undefined);
  useEffect(() => {
    fetch(`/api/outbound/tables/${encodeURIComponent(id)}/context`, { credentials: "same-origin" })
      .then((r) => (r.ok ? (r.json() as Promise<Ctx>) : null))
      .then(setCtx)
      .catch(() => setCtx(null));
  }, [id]);
  if (ctx === undefined) return <Shell><div aria-busy="true" /></Shell>;
  if (!ctx) notFound();
  return <Shell><PipelineTable tableId={id} threadId={ctx.threadId} openReview={sp.get("review") === "1"} ask={sp.get("ask") ?? undefined} back={ctx.play ? [`/outbound/plays/${ctx.play.id}`, ctx.play.name] : undefined} /><ImportedToast /></Shell>;
}
