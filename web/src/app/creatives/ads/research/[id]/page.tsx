"use client";
// One research pass: what we found, the ideas to approve, the pictures.
import { use } from "react";
import Link from "next/link";
import { AgentPage } from "@/components/gtm-ui";
import { PageHeader } from "@/components/ui";
import { Icon } from "@/components/icons";
import { ResearchView } from "@/components/ad-engine";

export default function ResearchPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  return (
    <AgentPage>
      <PageHeader title="Research" sub="What buyers say, what competitors run, and ideas for you to pick" back={["/creatives/ads", "Make an ad"]} actions={<Link className="btn" href="/creatives/library"><Icon name="check" size={14} />Approved creatives</Link>} />
      <ResearchView id={id} />
    </AgentPage>
  );
}
