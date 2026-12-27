"use client";
// Desktop app: talking-head video and webinar clips need the video render service, which isn't in the app yet
//.
import Link from "next/link";
import { AgentPage } from "@/components/gtm-ui";
import { PageHeader } from "@/components/ui";

export function SoonPage({ title }: { title: string }) {
  return (
    <AgentPage>
      <PageHeader title={<>{title} <span className="sxsoon">Soon</span></>} sub="Coming to the desktop app" />
      <Link className="btn" href="/creatives">Back to Creatives</Link>
    </AgentPage>
  );
}
