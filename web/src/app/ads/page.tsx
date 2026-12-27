"use client";
// Ads › Google Ads. Not connected: one job, Connect Google Ads. Signed in, no account picked: pick them here.
// Connected: the totals for the range and every campaign, as Google Ads' own campaigns table, read live (read-only).
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { Shell } from "@/components/shell";
import { Empty, PageHeader, Stat, Stats, Status } from "@/components/ui";
import { AgentMark } from "@/components/agent-mark";
import { GoogleAdsAccounts } from "@/app/connections/google-ads-accounts";
import { everyVisible } from "@/lib/poll";
import { money, n0, pct, RANGES } from "@/lib/ads-format";

type Nums = { impressions: number; clicks: number; cost: number; conversions: number; value: number };
type Campaign = Nums & { id: string; account: string; accountName: string; name: string; status: string; type: string; budget: number | null; bidding: string };
type Data = { state: string; error: string | null; accounts: { id: string; name: string }[]; campaigns: Campaign[]; total: Nums; currency: string };


export default function GoogleAds() {
  const [range, setRange] = useState(30); const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(`/api/ads/overview?range=${range}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(j.error ?? "Couldn't read Google Ads"); else { setErr(""); setD(j); } }).catch(() => setErr("Couldn't read Google Ads")), [range]);
  useEffect(() => { setD(null); void load(); }, [load]);
  useEffect(() => everyVisible(() => void load(), 15 * 60_000), [load]);
  const cur = d?.currency || "USD";

  return (
    <Shell>
      <PageHeader icon={<AgentMark agent="ads" size={28} />} title="Google Ads" sub={d?.state === "ready" ? `${d.accounts.map((a) => a.name).join(", ")} · read live from your account` : "Your campaigns, and new ones built from what your competitors bid on"}
        actions={d?.state === "ready" ? <>
          <div className="seg" role="group" aria-label="Range">{RANGES.map(([v, l]) => <button key={v} className={range === v ? "on" : ""} onClick={() => setRange(v)}>{l}</button>)}</div>
          <Link className="btn primary" href="/ads/keywords">Plan new keywords</Link>
        </> : undefined} />
      {err && <div className="nudge small" role="alert" style={{ marginBottom: 16 }}>{err}</div>}
      {!d && !err ? <div className="small dim">Reading your Google Ads…</div>
        : d?.state === "not_connected" ? <Empty icon="megaphone" title="Connect Google Ads" text="See every campaign, ad group, keyword and search term with its numbers. We only read; nothing changes in your account unless you approve it."
            action={<div className="row" style={{ gap: 8, justifyContent: "center" }}><a className="btn primary" href="/api/connections/google-ads/start" target="_top">Connect Google Ads</a><Link className="btn" href="/ads/keywords">Plan keywords first</Link></div>} />
        : d?.state === "reconnect" ? <Empty icon="megaphone" title="Reconnect Google Ads" text={d.error ?? "Google signed us out"} action={<a className="btn primary" href="/api/connections/google-ads/start" target="_top">Reconnect Google Ads</a>} />
        : d?.state === "pick_accounts" ? <div className="tcard" style={{ padding: 16 }}><GoogleAdsAccounts onDone={() => void load()} /></div>
        : d ? <>
          <Stats>
            <Stat label="Cost" value={money(d.total.cost, cur)} />
            <Stat label="Clicks" value={n0(d.total.clicks)} note={`${pct(d.total.clicks, d.total.impressions)} CTR`} />
            <Stat label="Conversions" value={n0(d.total.conversions)} />
            <Stat label="Cost / conv." value={d.total.conversions ? money(d.total.cost / d.total.conversions, cur) : "–"} />
          </Stats>
          <div className="tcard" style={{ marginTop: 20 }}><div className="tscroll"><table className="dt ah">
            <thead><tr><th>Campaign</th><th>Status</th><th>Type</th><th className="num">Budget</th><th className="num">Impr.</th><th className="num">Clicks</th><th className="num">CTR</th><th className="num">Avg. CPC</th><th className="num">Cost</th><th className="num">Conversions</th><th className="num">Cost / conv.</th></tr></thead>
            <tbody>
              {d.campaigns.map((c) => (
                <tr key={`${c.account}:${c.id}`}>
                  <td><Link className="lnk" href={`/ads/campaigns/${c.account}/${c.id}?range=${range}`}>{c.name}</Link>{d.accounts.length > 1 && <div className="tiny dim">{c.accountName}</div>}</td>
                  <td><Status tone={c.status === "Enabled" ? "good" : "mute"}>{c.status}</Status></td>
                  <td className="small">{c.type}</td>
                  <td className="num">{c.budget !== null ? `${money(c.budget, cur)}/day` : "–"}</td>
                  <td className="num">{n0(c.impressions)}</td><td className="num">{n0(c.clicks)}</td><td className="num">{pct(c.clicks, c.impressions)}</td>
                  <td className="num">{c.clicks ? money(c.cost / c.clicks, cur) : "–"}</td><td className="num">{money(c.cost, cur)}</td>
                  <td className="num">{c.conversions ? c.conversions.toLocaleString("en-US") : "0"}</td><td className="num">{c.conversions ? money(c.cost / c.conversions, cur) : "–"}</td>
                </tr>
              ))}
              {!d.campaigns.length && <tr><td colSpan={11}><Empty icon="megaphone" title="No campaigns in this account yet" text="Build them from what your competitors bid on." action={<Link className="btn primary" href="/ads/keywords">Plan new keywords</Link>} /></td></tr>}
            </tbody>
          </table></div></div>
        </> : null}
    </Shell>
  );
}
