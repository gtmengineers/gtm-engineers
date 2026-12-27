import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { AgentEditor } from "@/components/outbound-agents";

// An agent's editor: Configuration · Prompt · Assistant.
export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense><AgentEditor id={id} /></Suspense></Shell>;
}
