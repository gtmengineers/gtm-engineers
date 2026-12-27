"use client";
// Campaign report, from the customer's own tool: delivered, click rate first (opens are inflated by Apple Mail),
// unsubscribes, the first 24 hours, clicks per link and the click map.
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense } from "react";
import { AgentPage, Line } from "@/components/gtm-ui";
import { Empty, List, PageHeader, Row, Section, Stat, Stats } from "@/components/ui";
import { useGtm } from "@/lib/gtm";
import { useNlSync } from "@/lib/gtm/nlsend";
import { isLive } from "@/lib/mode";

const nlDate = (d: string) => new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" });

export default function Reports() { return <AgentPage agent="newsletter"><Suspense><Body /></Suspense></AgentPage>; }

function Body() {
  const g = useGtm(); const router = useRouter(); const sel = useSearchParams().get("i"); useNlSync();
  const sent = g.newsletter.issues.filter((i) => i.state === "sent" && i.stats).sort((a, b) => b.sendAt.localeCompare(a.sendAt));
  const i = sent.find((x) => x.id === sel) ?? sent[0];
  const copy = isLive() && g.newsletter.tool?.key === "copy";
  if (!i) return <><PageHeader title="Reports" /><Empty icon="bars" title="No reports yet" text={copy ? `Results stay in ${g.newsletter.tool?.name} for now` : isLive() && !g.newsletter.tool ? "Connect Mailchimp or Kit and results come from there" : "They show here after your first send."} /></>;
  const st = i.stats!; const avg = sent.reduce((n, x) => n + x.stats!.clicks / Math.max(1, x.stats!.delivered), 0) / sent.length;
  const pct = (n: number) => `${(n / Math.max(1, st.delivered) * 100).toFixed(1)}%`;
  const up = st.clicks / Math.max(1, st.delivered) >= avg;
  return (
    <div>
      <PageHeader title="Reports" sub={`#${i.no} · sent ${nlDate(i.sendAt)} · from ${g.newsletter.tool?.name}`}
        actions={<select className="input" aria-label="Issue" style={{ width: 320 }} value={i.id} onChange={(e) => router.replace(`/newsletter/reports?i=${e.target.value}`)}>{sent.map((x) => <option key={x.id} value={x.id}>#{x.no} · {nlDate(x.sendAt)} · {x.subject}</option>)}</select>} />
      <Stats>
        <Stat label="Delivered" value={st.delivered.toLocaleString("en-US")} />
        <Stat label="Click rate" value={pct(st.clicks)} note={`Average ${(avg * 100).toFixed(1)}%`} tone={up ? "good" : "bad"} />
        <Stat label="Clicks" value={st.clicks} />
        <Stat label="Open rate" value={pct(st.opens)} note={<span title="Apple Mail opens every email it receives, so this is higher than the real number. Use click rate instead.">Overstated by Apple Mail</span>} />
        <Stat label="Unsubscribed" value={st.unsubs} />
      </Stats>
      {/* Live: the tool's own numbers; the first-24-hours curve only when the tool gives it. */}
      <div className={st.first24.length ? "grid2 ob-pair" : ""}>
        {st.first24.length > 0 && <Section title={<span title="Share of the first day's clicks, in 3-hour blocks after sending">Clicks in the first 24 hours</span>}><div className="card"><Line data={st.first24.map((x) => Math.round(x * 100))} unit="%" labels={["0h", "3h", "6h", "9h", "12h", "15h", "18h", "21h"]} /></div></Section>}
        <Section title="Clicks per link">{st.links.length ? <List>{st.links.map((l) => <Row key={l.url} title={<span className="mono small">{l.url}</span>} right={<b className="small">{l.clicks}</b>} />)}</List> : <span className="small dim">{g.newsletter.tool?.name} doesn&apos;t give clicks per link here</span>}</Section>
      </div>
      {i.blocks.length > 0 && <Section title="Click map">
        <div className="nlpaper"><div className="nlbody clickmap" style={{ padding: 20 }}>{i.blocks.filter((b) => b.kind === "heading" || b.kind === "button").map((b) => { const l = st.links.find((x) => x.url === b.href); return b.kind === "button" ? <div key={b.id} style={{ textAlign: "center", padding: 12 }}><a className="nlbtn">{b.text}{l && <span className="pct">{Math.round(l.clicks / st.clicks * 100)}%</span>}</a></div> : <div key={b.id} style={{ fontWeight: 800, fontSize: 16, padding: "8px 0" }}>{b.text}</div>; })}</div></div>
      </Section>}
    </div>
  );
}
