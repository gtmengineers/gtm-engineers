// The landing page builder's canvas editor. Workspace-level: any agent's pages open here (ABM › Pages links
// too). /pages/sample opens the Fernway sample (demo).
import { Suspense } from "react";
import { Shell } from "@/components/shell";
import { LpEditor, OpenSample } from "@/components/lp-editor/editor";

export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return <Shell><Suspense>{id === "sample" ? <OpenSample /> : <LpEditor id={id} />}</Suspense></Shell>;
}
