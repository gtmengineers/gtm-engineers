"use client";
// Audience growth, from the customer's newsletter tool: subscribers per month, new and unsubscribed.
import { AgentPage, Line } from "@/components/gtm-ui";
import { LiveEmpty } from "@/components/live-empty";
import { isLive } from "@/lib/mode";
import { Empty, PageHeader, Section, Stat, Stats } from "@/components/ui";
import Link from "next/link";
import { useGtm } from "@/lib/gtm";
import { growth } from "@/lib/demo-lazy";
import { useNlAudiences } from "@/lib/gtm/nlsend";

export default function Audience() {
  const g = useGtm(); const gr: ReturnType<typeof growth> = isLive() ? [] : growth(); const a = useNlAudiences();
  // Live: the list and segments read from their own Mailchimp or Kit (no history yet: today's numbers only).
  if (isLive() && a?.tool) {
    const lists = a.lists ?? []; const segs = a.segments ?? [];
    return (
      <AgentPage agent="newsletter">
        <PageHeader title="Audience" sub={a.name} />
        <Stats>{lists.slice(0, 4).map((l) => <Stat key={l.id} label={l.name} value={l.count !== null ? l.count.toLocaleString("en-US") : "–"} note="Subscribers" />)}</Stats>
        <Section title={<>Segments <span className="dim" style={{ fontWeight: 400 }}>{segs.length}</span></>}>
          {segs.length ? <div className="tcard"><table className="dt"><thead><tr><th>Segment</th><th className="num">People</th></tr></thead>
            <tbody>{segs.map((x) => <tr key={x.id}><td><b>{x.name}</b></td><td className="num">{x.count !== null ? x.count.toLocaleString("en-US") : "–"}</td></tr>)}</tbody></table></div>
            : <span className="small dim">No segments in {a.name} yet</span>}
        </Section>
      </AgentPage>
    );
  }
  if (isLive() && a === undefined) return <AgentPage agent="newsletter"><PageHeader title="Audience" /><div className="row small dim"><span className="spin" />Reading your list</div></AgentPage>;
  if (isLive()) return <AgentPage agent="newsletter"><LiveEmpty title="Audience" icon="users" heading={a?.error ? a.error : "Connect Mailchimp or Kit"} text={g.newsletter.tool?.key === "copy" ? `Your list stays in ${g.newsletter.tool.name} for now` : "Subscribers and segments come from your own newsletter tool."} href="/connections#mailchimp" cta="Connect your newsletter tool" /></AgentPage>;
  const t = g.newsletter.tool;
  // Nothing to show until a tool is connected.
  if (!t) return <AgentPage agent="newsletter"><PageHeader title="Audience" /><Empty icon="users" title="Connect your newsletter tool" text="Subscribers and growth come from your own tool." action={<Link className="btn primary" href="/newsletter">Connect a tool</Link>} /></AgentPage>;
  return (
    <AgentPage agent="newsletter">
      <PageHeader title="Audience" sub={`${t.audience} · ${t.name}`} />
      <Stats>
        <Stat label="Subscribers" value={gr.at(-1)!.subs.toLocaleString("en-US")} note={`+${gr.at(-1)!.subs - gr[0]!.subs} in 6 months`} tone="good" />
        <Stat label="Unsubscribed this month" value={gr.at(-1)!.unsubs} />
      </Stats>
      {/* Chart and table side by side, so the chart keeps the same type size as every other chart */}
      <div className="grid2 ob-pair">
      <Section title="Subscribers"><div className="card"><Line data={gr.map((x) => x.subs)} labels={gr.map((x) => x.month)} /></div></Section>
      <Section title="By month">
        <div className="tcard"><table className="dt"><thead><tr><th>Month</th><th className="num">Subscribers</th><th className="num">New</th><th className="num">Unsubscribed</th></tr></thead>
          <tbody>{gr.map((x, k) => <tr key={x.month}><td><b>{x.month}</b></td><td className="num">{x.subs.toLocaleString("en-US")}</td><td className="num">{k ? x.subs - gr[k - 1]!.subs + x.unsubs : "–"}</td><td className="num">{x.unsubs}</td></tr>)}</tbody></table></div>
      </Section>
      </div>
    </AgentPage>
  );
}
