"use client";
// Newsletter settings: the connected tool, how often, what goes in, who it's from, draft-only.
import { AgentPage, NlSettings } from "@/components/gtm-ui";
import { Empty, List, PageHeader, Row, Section, Status } from "@/components/ui";
import { ToolLogo } from "@/components/tool-logo";
import Link from "next/link";
import { gtm, useGtm } from "@/lib/gtm";

export default function NewsletterSettings() {
  const g = useGtm(); const t = g.newsletter.tool;
  return (
    <AgentPage agent="newsletter">
      <div className="ob-narrow">
        <PageHeader title="Settings" sub={t ? (t.key === "copy" ? `${t.name} · copy and paste` : `${t.name}${t.count ? ` · ${t.count.toLocaleString("en-US")} subscribers` : ""}`) : "Not connected"} />
        <Section title="Newsletter tool">
          {t ? <List><Row icon={<ToolLogo name={t.name} size={28} />} title={t.name} meta={t.key === "copy" ? "You copy each approved issue into it" : `${t.audience}${t.count ? ` · ${t.count.toLocaleString("en-US")} subscribers` : ""}`} right={<><Status tone="good">{t.key === "copy" ? "Copy and paste" : "Connected"}</Status><button className="btn ghost small" onClick={() => gtm.disconnectTool()}>{t.key === "copy" ? "Pick another tool" : "Disconnect"}</button></>} /></List>
            : <Empty icon="mail" title="Not connected" action={<Link className="btn primary" href={g.newsletter.setup === "connect" ? "/newsletter" : "/newsletter/connections"}>Connect a tool</Link>} />}
        </Section>
        <Section title="How it goes out"><div className="card"><NlSettings /></div></Section>
      </div>
    </AgentPage>
  );
}
