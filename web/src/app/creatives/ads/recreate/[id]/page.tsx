"use client";
// Recreate a video ad: one recreation, storyboard → shots → check. See components/ad-recreate.tsx.
import { use } from "react";
import { AgentPage } from "@/components/gtm-ui";
import { PageHeader } from "@/components/ui";
import { Recreate } from "@/components/ad-recreate";

export default function RecreatePage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  return (
    <AgentPage>
      <PageHeader title="Recreate a video ad" sub="Same shots and rhythm, your product and words" back={["/creatives/ads?mode=recreate", "Make an ad"]} />
      <Recreate id={id} />
    </AgentPage>
  );
}
