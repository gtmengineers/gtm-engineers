"use client";
// Performance › Bing: the same tiles and tables as Search Console, from the customer's own Bing Webmaster Tools key.
// Shown below Google's numbers; not connected → one line to connect. Demo: made-up numbers once Bing is connected on
// Connections.
import Link from "next/link";
import { useEffect, useState, type ReactNode } from "react";
import { useSort } from "@/components/datatable";
import { Section, SkelStrip } from "@/components/ui";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";

type Totals = { clicks: number; impressions: number; ctr: number; position: number };
type Line = { key: string; clicks: number; impressions: number; ctr: number; position: number };
type Report = { site: string; start: string; end: string; totals: Totals; before: Totals; queries: Line[]; pages: Line[] };
const fmt = (n: number) => n.toLocaleString("en-US");
const DAYS: Record<string, number> = { "7d": 7, "28d": 28, "3m": 91, "16m": 180 };

export function demoReport(site: string, range: string): Report {
  const f = (DAYS[range] ?? 28) / 28;
  const q = (key: string, c: number, i: number, p: number): Line => ({ key, clicks: Math.round(c * f), impressions: Math.round(i * f), ctr: Math.round((c / i) * 1000) / 10, position: p });
  const queries = [q("contract review software", 14, 420, 6.2), q("fernway", 31, 96, 1.1), q("nda template", 9, 610, 9.4), q("contract management for small teams", 5, 180, 11.3), q("e-signature for startups", 3, 240, 14.8), q("contract review checklist", 6, 300, 8.1)];
  const pages = [q(`https://www.${site}/`, 34, 210, 2.3), q(`https://www.${site}/blog/nda-template`, 10, 640, 9.1), q(`https://www.${site}/product/contract-review`, 15, 460, 6.6), q(`https://www.${site}/blog/contract-review-checklist`, 7, 330, 8.4)];
  const sum = (k: "clicks" | "impressions") => pages.reduce((n, p) => n + p[k], 0);
  return { site: `https://www.${site}/`, start: "", end: "", totals: { clicks: sum("clicks"), impressions: sum("impressions"), ctr: Math.round((sum("clicks") / sum("impressions")) * 1000) / 10, position: 7.4 },
    before: { clicks: Math.round(sum("clicks") * 0.82), impressions: Math.round(sum("impressions") * 0.9), ctr: 3.6, position: 8.1 }, queries, pages };
}

/** `off` replaces the connect line when Bing isn't connected; `head` shows above Bing's numbers (Performance without
 *  Search Console). */
export function BingSection({ site, range = "28d", off, head }: { site: string; range?: string; off?: ReactNode; head?: ReactNode }) {
  const s = useStore(); const live = isLive();
  const demoOn = !live && !!s.connections.tools?.["bing-webmaster"];
  const [d, setD] = useState<Report | null>(null); const [err, setErr] = useState<{ code?: string; error: string } | null>(null);
  const [tab, setTab] = useState<"queries" | "pages">("queries");
  useEffect(() => {
    if (!live) { setD(demoOn ? demoReport(site || "fernway.io", range) : null); return; }
    if (!site) return; let on = true; setD(null); setErr(null);
    fetch(`/api/search/bing?domain=${encodeURIComponent(site)}&range=${range}`, { cache: "no-store" })
      .then(async (r) => { const j = await r.json().catch(() => ({})); if (!on) return; if (r.ok && j.data) setD(j.data); else setErr({ code: j.code, error: j.error ?? "Bing didn't answer" }); })
      .catch(() => on && setErr({ error: "You're offline" }));
    return () => { on = false; };
  }, [live, site, range, demoOn]);

  if (((!live && !demoOn) || err?.code === "not_connected") && off !== undefined) return <>{off}</>;
  if (head) return <>{head}<BingBody d={d} err={err} tab={tab} setTab={setTab} /></>;
  return <BingBody d={d} err={err} tab={tab} setTab={setTab} notConnected={(!live && !demoOn) || err?.code === "not_connected"} />;
}

function BingBody({ d, err, tab, setTab, notConnected }: { d: Report | null; err: { code?: string; error: string } | null; tab: "queries" | "pages"; setTab: (t: "queries" | "pages") => void; notConnected?: boolean }) {
  if (notConnected) return <div className="connline small" style={{ marginBottom: 24 }}><span className="dim">Bing searches and clicks come from Bing Webmaster Tools</span><Link className="btn small" href="/connections#bing-webmaster">Connect Bing</Link></div>;
  if (err) return <div className="connline small" style={{ marginBottom: 24 }}><span className="dim">Bing: {err.error}</span><Link className="btn small" href="/connections#bing-webmaster">Check the connection</Link></div>;
  if (!d) return <Section title="Bing"><SkelStrip /></Section>;
  const t = d.totals, b = d.before;
  const tile = (label: string, v: string, delta: number, better: "up" | "down" = "up", unit = "") => (
    <div className="stat" title="vs the period before"><span className="stl">{label}</span><span className="stv">{v}</span>
      <span className={`stn ${(better === "down" ? delta < 0 : delta > 0) ? "good" : ""}`}>{delta > 0 ? "+" : ""}{Number.isInteger(delta) ? fmt(delta) : delta.toFixed(1)}{unit}</span></div>
  );
  return (
    <Section title={<span title={`Bing Webmaster Tools · ${d.site}`}>Bing</span>}
      action={<div className="chips"><button className={tab === "queries" ? "on" : ""} onClick={() => setTab("queries")}>Queries {d.queries.length}</button><button className={tab === "pages" ? "on" : ""} onClick={() => setTab("pages")}>Pages {d.pages.length}</button></div>}>
      <div className="ptiles">
        {tile("Clicks", fmt(t.clicks), t.clicks - b.clicks)}
        {tile("Impressions", fmt(t.impressions), t.impressions - b.impressions)}
        {tile("CTR", `${t.ctr}%`, Math.round((t.ctr - b.ctr) * 10) / 10, "up", " pts")}
        {tile("Avg position", t.position ? t.position.toFixed(1) : "–", Math.round((t.position - b.position) * 10) / 10, "down")}
      </div>
      {(tab === "queries" ? d.queries : d.pages).length ? <BTable rows={(tab === "queries" ? d.queries : d.pages).map((r) => ({ ...r, key: tab === "pages" ? r.key.replace(/^https?:\/\/[^/]+/, "") || "/" : r.key }))} kind={tab} />
        : <div className="small dim">Nothing from Bing in this range</div>}
      <p className="tiny dim" style={{ marginTop: 8 }} title="Bing updates searches and pages once a week, and site totals daily">Searches and pages by week · totals by day</p>
    </Section>
  );
}

function BTable({ rows, kind }: { rows: Line[]; kind: "queries" | "pages" }) {
  const { sorted, Th } = useSort(rows, "clicks");
  return (
    <div className="tcard"><table className="dt ah">
      <thead><tr><th className="rank">#</th><Th k="key">{kind === "queries" ? "Query" : "Page"}</Th><Th k="clicks" num>Clicks</Th><Th k="impressions" num>Impressions</Th><Th k="ctr" num>CTR</Th><Th k="position" num>Position</Th></tr></thead>
      <tbody>{sorted.slice(0, 100).map((r, i) => <tr key={r.key}>
        <td className="rank">{i + 1}</td><td><span className={kind === "pages" ? "lnk" : ""}>{r.key}</span></td>
        <td className="num">{fmt(r.clicks)}</td><td className="num">{fmt(r.impressions)}</td><td className="num">{r.ctr}%</td>
        <td className="num">{r.position ? r.position.toFixed(1) : <span className="dim">–</span>}</td>
      </tr>)}</tbody>
    </table>{sorted.length > 100 && <div className="tiny dim" style={{ padding: 8 }}>Top 100 of {fmt(sorted.length)}</div>}</div>
  );
}
