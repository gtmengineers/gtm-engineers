"use client";
// Ads › one Google Ads campaign: its ad groups, keywords (with Quality Score) and the searches that
// triggered its ads, as Google Ads shows them. Read live, read-only.
import { useEffect, useState } from "react";
import { useParams, useSearchParams } from "next/navigation";
import { Shell } from "@/components/shell";
import { Empty, PageHeader, Status } from "@/components/ui";
import { money, n0, pct, RANGES } from "@/lib/ads-format";

type Nums = { impressions: number; clicks: number; cost: number; conversions: number };
type Data = { adGroups: (Nums & { id: string; name: string; status: string })[]; keywords: (Nums & { id: string; adGroup: string; text: string; match: string; status: string; qs: number | null })[]; searchTerms: (Nums & { term: string; adGroup: string; status: string })[]; currency: string };

export default function Campaign() {
  const { account, id } = useParams<{ account: string; id: string }>(); const sp = useSearchParams();
  const [range, setRange] = useState(Number(sp.get("range")) || 30); const [tab, setTab] = useState<"groups" | "keywords" | "terms">("groups");
  const [d, setD] = useState<Data | null>(null); const [err, setErr] = useState(""); const [name, setName] = useState("");
  useEffect(() => {
    setD(null);
    fetch(`/api/ads/campaign?account=${account}&id=${id}&range=${range}`, { cache: "no-store" }).then(async (r) => { const j = await r.json().catch(() => ({})); if (!r.ok) setErr(j.error ?? "Couldn't read that campaign"); else { setErr(""); setD(j); } }).catch(() => setErr("Couldn't read that campaign"));
    fetch(`/api/ads/overview?range=${range}`, { cache: "no-store" }).then((r) => r.json()).then((j) => setName(j.campaigns?.find((c: { id: string }) => c.id === id)?.name ?? "")).catch(() => {});
  }, [account, id, range]);
  const cur = d?.currency ?? "USD"; const groupName = new Map((d?.adGroups ?? []).map((g) => [g.id, g.name]));
  const cells = (x: Nums) => <><td className="num">{n0(x.impressions)}</td><td className="num">{n0(x.clicks)}</td><td className="num">{pct(x.clicks, x.impressions)}</td><td className="num">{x.clicks ? money(x.cost / x.clicks, cur) : "–"}</td><td className="num">{money(x.cost, cur)}</td><td className="num">{x.conversions || 0}</td><td className="num">{x.conversions ? money(x.cost / x.conversions, cur) : "–"}</td></>;
  const heads = <><th className="num">Impr.</th><th className="num">Clicks</th><th className="num">CTR</th><th className="num">Avg. CPC</th><th className="num">Cost</th><th className="num">Conv.</th><th className="num">Cost / conv.</th></>;
  return (
    <Shell>
      <PageHeader back={["/ads", "Google Ads"]} title={name || "Campaign"} sub="Read live from your Google Ads account"
        actions={<div className="seg" role="group" aria-label="Range">{RANGES.map(([v, l]) => <button key={v} className={range === v ? "on" : ""} onClick={() => setRange(v)}>{l}</button>)}</div>} />
      <div className="seg" role="tablist" style={{ marginBottom: 16 }}>
        {([["groups", `Ad groups${d ? ` ${d.adGroups.length}` : ""}`], ["keywords", `Keywords${d ? ` ${d.keywords.length}` : ""}`], ["terms", "Search terms"]] as const).map(([k, l]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l}</button>)}
      </div>
      {err && <div className="nudge small" role="alert">{err}</div>}
      {!d && !err ? <div className="small dim">Reading the campaign…</div> : d && <div className="tcard"><div className="tscroll"><table className="dt ah">
        {tab === "groups" && <><thead><tr><th>Ad group</th><th>Status</th>{heads}</tr></thead><tbody>{d.adGroups.map((g) => <tr key={g.id}><td>{g.name}</td><td><Status tone={g.status === "Enabled" ? "good" : "mute"}>{g.status}</Status></td>{cells(g)}</tr>)}</tbody></>}
        {tab === "keywords" && <><thead><tr><th>Keyword</th><th>Match type</th><th>Ad group</th><th className="num" title="Google's 1–10 score for expected clicks, ad relevance and landing page">Quality Score</th>{heads}</tr></thead><tbody>{d.keywords.map((k) => <tr key={`${k.adGroup}:${k.id}`}><td>{k.text}</td><td className="small">{k.match}</td><td className="small">{groupName.get(k.adGroup) ?? ""}</td><td className="num">{k.qs ?? "–"}</td>{cells(k)}</tr>)}</tbody></>}
        {tab === "terms" && <><thead><tr><th>Search term</th><th>Ad group</th><th>Added</th>{heads}</tr></thead><tbody>{d.searchTerms.map((t) => <tr key={`${t.adGroup}:${t.term}`}><td>{t.term}</td><td className="small">{t.adGroup}</td><td className="small">{t.status === "added" ? "Keyword" : t.status === "excluded" ? "Negative" : "–"}</td>{cells(t)}</tr>)}</tbody></>}
      </table>
      {((tab === "groups" && !d.adGroups.length) || (tab === "keywords" && !d.keywords.length) || (tab === "terms" && !d.searchTerms.length)) && <Empty icon="search" title="Nothing in this range" text="Try 90 days." />}
      </div></div>}
    </Shell>
  );
}
