"use client";
// You against up to 4 competitors, side by side: the search numbers, or Site structure: sections down the
// side, you and each competitor across.
import { ENGINES } from "@/lib/search-kit";
import { useState } from "react";
import { fmt, Shell } from "@/components/shell";
import { explore, nameOf } from "@/lib/competitors";
import { useStore } from "@/lib/store";
import { CheckChips, Empty, PageHeader } from "@/components/ui";
import { isLive } from "@/lib/mode";
import Link from "next/link";
import { Favicon } from "@/components/datatable";
import { StructureCompare, useStructures } from "@/components/site-structure";

export default function Compare() {
  const s = useStore();
  const [picked, setPick] = useState<string[] | null>(null);
  const [view, setView] = useState<"search" | "structure">(() => (typeof window !== "undefined" && new URLSearchParams(window.location.search).get("view") === "structure" ? "structure" : "search"));
  // Live: only Site structure (the search side-by-side needs estimates we don't have yet; never show made-up numbers).
  if (isLive()) return <CompareLive />;
  const site = s.context?.site ?? "fernway.io";
  // With nothing tracked yet, open on the top 3 competitors found at setup, not on "0 of 4".
  const on = s.competitors.filter((c) => c.on).map((c) => c.domain);
  const all = on.length ? on : s.competitors.map((c) => c.domain);
  const pick = picked ?? all.slice(0, on.length ? 4 : 3);
  const cols = [site, ...pick].map((d) => explore(s, d));
  const me = cols[0]!;
  const mineSet = new Set(me.rows.map((r) => r.keyword));
  const metric = (label: string, get: (x: typeof me) => number, money = false) => {
    const best = Math.max(...cols.map(get));
    return <tr><td><b>{label}</b></td>{cols.map((x) => <td key={x.domain} className="num" style={get(x) === best ? { fontWeight: 600, color: "var(--ink)" } : undefined}>{money ? "$" : ""}{fmt(get(x))}</td>)}</tr>;
  };
  return (
    <Shell>
      <PageHeader back={["/competitors", "Competitors"]} title="Compare" sub={view === "structure" ? "Pages and share of search traffic, by section" : <span title="Bold = the highest in each row. Traffic and links are estimates, like any SEO tool's.">You and up to 4 competitors</span>} />
      <div className="rbar"><div className="tabs"><button className={view === "search" ? "on" : ""} onClick={() => setView("search")}>Search</button><button className={view === "structure" ? "on" : ""} onClick={() => setView("structure")}>Site structure</button></div></div>
      <div className="rbar"><CheckChips label="Competitors to compare (up to 4)" value={pick} onChange={(v) => setPick(v.slice(0, 4))}
        options={all.map((d) => ({ value: d, label: nameOf(d), icon: <Favicon domain={d} size={14} />, hint: !pick.includes(d) && pick.length >= 4 ? "Up to 4: untick one first" : undefined }))} /><span className="tiny dim">{pick.length} of 4</span></div>
        {view === "structure" ? <StructureCompare domains={pick} /> : <div className="tcard"><table className="dt">
          <thead><tr><th />{cols.map((x) => <th key={x.domain} className="num">{nameOf(x.domain)}{x.mine && <span className="tag acc" style={{ marginLeft: 8 }}>You</span>}</th>)}</tr></thead>
          <tbody>
            {metric("Strength", (x) => x.strength)}
            {metric("Traffic / mo", (x) => x.traffic)}
            {metric("Keywords", (x) => x.keywords)}
            {metric("Top 3 keywords", (x) => x.buckets[0]!.n)}
            {metric("Ref. domains", (x) => x.refDomains)}
            {metric("Traffic value / mo", (x) => x.value, true)}
            {metric(`In AI answers (of ${s.prompts.length * ENGINES.length})`, (x) => x.ai.length)}
            <tr><td><b>Beat you on</b></td>{cols.map((x) => <td key={x.domain} className="num">{x.mine ? "—" : x.rows.filter((r) => r.pos <= 20 && !r.keyword.startsWith(nameOf(x.domain).toLowerCase()) && (r.you == null || r.you > r.pos)).length}</td>)}</tr>
            <tr><td><b>Shared keywords</b></td>{cols.map((x) => <td key={x.domain} className="num">{x.mine ? "—" : x.rows.filter((r) => mineSet.has(r.keyword)).length}</td>)}</tr>
          </tbody>
        </table></div>}
    </Shell>
  );
}

function CompareLive() {
  const { data } = useStructures();
  const has = !!data?.sites.length;
  return <Shell>
    <PageHeader back={["/competitors", "Competitors"]} title="Compare" sub={has ? "Pages and share of search traffic, by section" : undefined} />
    {!data || has ? <><div className="rbar"><div className="tabs"><button className="on">Site structure</button></div></div><StructureCompare /></>
      : <Empty icon="users" title="Compare opens after competitor research" text="It runs on its own tonight, or start it from Competitors." action={<Link className="btn small" href="/competitors">Open Competitors</Link>} />}
  </Shell>;
}
