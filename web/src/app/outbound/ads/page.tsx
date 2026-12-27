"use client";
// ABM ads: New campaign (accounts, a tier or a cluster → reach → 1:1 or 1:few drafts); campaigns grouped 1:1 / 1:few;
// open one to see its results per company, with names linking to the account and Follow up (a play). Uses our own
// LinkedIn connection ("LinkedIn Ads"), never a supplier's.
import { Suspense as LiveSuspense, useState } from "react";
import { Shell as LiveShell } from "@/components/shell";
import { isLive } from "@/lib/mode";
import { LiveAds } from "@/components/abm-ads-live";
import Link from "next/link";
import { AbmPage, campaignState, TierTag } from "@/components/abm-ui";
import { Favicon, MetricStrip } from "@/components/datatable";
import { Empty, PageHeader, Section, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { FollowUp, KindTag, NewCampaignDialog } from "@/components/account-ads-slot";
import { accOf, audience, MIN_AUDIENCE, money, useAbm, type Campaign } from "@/lib/abm";

// Live: our own LinkedIn client in components/abm-ads-live.tsx.
export default function Ads() { return isLive() ? <LiveShell><LiveSuspense><LiveAds /></LiveSuspense></LiveShell> : <AbmPage title="Ads"><Body /></AbmPage>; }


function Body() {
  const p = useAbm();
  const [making, setMaking] = useState(false);
  const live = p.campaigns.filter((c) => c.state === "live" || c.state === "paused");
  const res = live.flatMap((c) => c.results);
  const imp = res.reduce((s, r) => s + r.impressions, 0); const clicks = res.reduce((s, r) => s + r.clicks, 0);
  const groups: [string, string, typeof p.campaigns][] = [
    ["1:1", "One account each · 300+ members on LinkedIn", p.campaigns.filter((c) => c.kind === "one")],
    ["1:few", "Similar accounts together · tier or tier + industry", p.campaigns.filter((c) => c.kind !== "one")],
  ];
  return (
    <div>
      <PageHeader title="Ads" sub={p.settings.linkedin ? `LinkedIn Ads · ${p.settings.linkedin.account}` : "LinkedIn Ads not connected"}
        actions={<>{!p.settings.linkedin && <Link className="btn" href="/outbound/settings?tab=abm#linkedin">Connect LinkedIn Ads</Link>}<button className="btn primary" onClick={() => setMaking(true)}>New campaign</button></>} />
      {live.length > 0 && <MetricStrip items={[
        { label: "Spend", value: money(live.reduce((s, c) => s + c.spend, 0)), sub: `cap ${money(live.reduce((s, c) => s + c.cap, 0))} a month` },
        { label: "Impressions", value: imp.toLocaleString("en-US") },
        { label: "Clicks", value: clicks, sub: imp ? `${((clicks / imp) * 100).toFixed(2)}% CTR` : undefined },
        { label: "Companies engaged", value: `${res.filter((r) => r.engaged).length} of ${res.length}` },
      ]} />}
      <div style={{ height: 16 }} />
      {!p.campaigns.length ? <Empty icon="megaphone" title="No campaigns yet" action={<button className="btn" onClick={() => setMaking(true)}>New campaign</button>} /> : groups.map(([title, sub, list]) => list.length ? (
        <Section key={title} title={<span title={sub}>{title} <span className="dim small">· {list.length}</span></span>}>
          <div className="tcard"><table className="dt ah">
            <thead><tr><th>Campaign</th><th>Tier</th><th className="num" title="Up to 200 companies per campaign">Companies</th><th className="num" title={`LinkedIn needs ${MIN_AUDIENCE}+ members`}>Audience</th><th>Creative</th><th className="num">Daily</th><th>Status</th><th /></tr></thead>
            <tbody>{list.map((c) => <CampaignRow key={c.id} c={c} />)}</tbody>
          </table></div>
        </Section>) : null)}
      {making && <NewCampaignDialog onClose={() => setMaking(false)} />}
    </div>
  );
}

/** A campaign, and under it (opened) its results per company with names linking to the account and a Follow up. */
function CampaignRow({ c }: { c: Campaign }) {
  const p = useAbm(); const [open, setOpen] = useState(false);
  const aud = audience(p, c); const [tone, label] = campaignState(c, aud);
  const rows = [...c.results].filter((r) => r.impressions + r.clicks >= 3).sort((x, y) => y.clicks - x.clicks || y.impressions - x.impressions);
  return <>
    <tr>
      <td><span className="row" style={{ gap: 6, flexWrap: "nowrap" }}><button className="btn ghost small" aria-expanded={open} aria-label={open ? "Hide companies" : "Show companies"} onClick={() => setOpen(!open)} style={{ padding: "0 4px" }}><span style={{ display: "inline-flex", transform: open ? "none" : "rotate(-90deg)" }}><Icon name="down" size={12} /></span></button><Link href={`/outbound/ads/${c.id}`}><b>{c.name}</b></Link><KindTag kind={c.kind} /></span></td>
      <td><TierTag tier={c.tier} /></td>
      <td className="num">{c.companies.length}</td>
      <td className="num">{c.titles.length ? <span className={aud < MIN_AUDIENCE ? "warnt" : ""}>{aud}</span> : <span className="dim">–</span>}</td>
      <td style={{ maxWidth: 260, overflow: "hidden", textOverflow: "ellipsis" }} title={c.creative?.label}>{c.creative ? <>{c.creative.kind === "tla" ? <span className="tag mute">Thought Leader</span> : null} {c.creative.label}</> : <span className="dim">–</span>}</td>
      <td className="num">${c.daily}</td>
      <td><Status tone={tone}>{label}</Status></td>
      <td><Link className="btn small" href={`/outbound/ads/${c.id}`}>{c.state === "live" ? "See results" : label.startsWith("On hold") ? "Fix audience" : "Set up"}</Link></td>
    </tr>
    {open && (rows.length ? rows.map((r) => { const a = accOf(p, r.accountId); return (
      <tr key={r.accountId} className="subrow">
        <td style={{ paddingLeft: 36 }}><span className="row" style={{ gap: 8, flexWrap: "nowrap" }}>{a && <Favicon domain={a.domain} name={a.name} size={16} />}<Link href={`/outbound/accounts/${r.accountId}?tab=ads`}>{a?.name ?? r.accountId}</Link></span></td>
        <td colSpan={2} className="small dim">{r.impressions.toLocaleString("en-US")} impressions</td>
        <td className="num small">{r.clicks} clicks</td>
        <td className="small">{r.engaged ? <Status tone="good">Engaged</Status> : <span className="dim">–</span>}</td>
        <td colSpan={2} />
        <td>{a && <FollowUp account={{ entityId: a.id, abmAccountId: a.id, name: a.name, domain: a.domain, tier: a.tier ?? null, industry: a.industry, employees: a.employees }} />}</td>
      </tr>); }) : <tr className="subrow"><td colSpan={8} className="small dim" style={{ paddingLeft: 36 }}>{c.state === "live" || c.state === "paused" ? "No company has 3+ events yet (LinkedIn's rule)" : "Results per company show once it's live"}</td></tr>)}
  </>;
}
