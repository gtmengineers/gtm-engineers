"use client";
import { newSearchOn } from "@/lib/new-search";
// Search & AI › Settings: the tabs that only Search uses (Competitors, Pace). Rules live in Company › Brain › Rules.
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { Suspense, useEffect } from "react";
import { CompetitorPanel, MarketsPanel, PublishPanel } from "@/components/panels";
import { PACE, Shell } from "@/components/shell";
import { Glyph, List, PageHeader, Row, Status } from "@/components/ui";
import { act, useStore } from "@/lib/store";

// Examples live in Company › Brand › Knowledge, AI prompts on AI visibility › Prompts, and integrations in
// Search › Connections.
const TABS = [["competitors", "Competitors"], ["publish", "Publishing"], ["pause", "Pace"]] as const;
const HOVER: Record<string, string> = {
  publish: "Where approved pages go: a pull request on your GitHub, your Webflow blog, or a download.",
  sources: "Case studies, numbers, reports and videos Claude can quote, always with a link to the source.",
  competitors: "Changing these runs a new competitor check. New keyword ideas show up as suggestions in Content.",
  prompts: "Asked in AI assistants every Monday to track whether you're named.",
};

export default function SearchSettingsPage() { return <Shell><Suspense><SearchSettings /></Suspense></Shell>; }

function SearchSettings() {
  const s = useStore(); const router = useRouter();
  const asked = useSearchParams().get("tab");
  const tab = asked && TABS.some(([k]) => k === asked) ? asked : "competitors";
  // Old links to the moved tabs go to their one home.
  useEffect(() => { if (asked === "sources") router.replace("/company/brain#knowledge"); if (asked === "prompts") router.replace("/ai/prompts#manage"); if (asked === "integrations") router.replace("/search/connections"); }, [asked, router]);
  return (
    <div className="pgnarrow">
      <PageHeader title="Search & AI settings" sub={<span title="Changes apply to pages not written yet. Published pages aren't touched.">{s.context?.site}</span>}
      />
      <div className="tabs settabs" title={HOVER[tab]}>{TABS.map(([k, l]) => <button key={k} className={tab === k ? "on" : ""} onClick={() => router.replace(`/search/settings?tab=${k}`)}>{l}</button>)}</div>
      <div className="setlinks small dim">Also used by Search: <Link href="/company/brain#knowledge" title="Case studies, numbers and docs Claude can quote">Examples in Company › Knowledge</Link> · <Link href="/ai/prompts#manage" title="Asked in AI assistants every Monday">AI prompts</Link> · <Link href="/company/brain?tab=rules" title="Rules from your edits and “not a fit”">Rules in Company › Knowledge</Link></div>
      {tab === "competitors" && <div className="col" style={{ gap: 20 }}><div className="col" style={{ gap: 8 }}><b className="small">Markets</b><MarketsPanel /></div><div className="col" style={{ gap: 8 }}><b className="small">Competitors</b><CompetitorPanel /></div></div>}
      {tab === "publish" && <PublishPanel />}
      {tab === "pause" && <List><Row icon={<Glyph icon="calendar" tint="var(--n600)" />} title="Pace" meta="How many new pages start each month" right={<select className="input" aria-label="Pace" style={{ width: 170 }} value={s.cadence} onChange={(e) => act.setCadence(Number(e.target.value))}>{PACE.map(([n, l]) => <option key={n} value={n}>{l}</option>)}</select>} /><Row icon={<Glyph icon="sparkles" tint="var(--n600)" />} title="New Search" meta="Search opens as a chat with your work beside it. Off: these screens." right={<>{newSearchOn(s) && <a className="btn small" href="/agent/search">Open it</a>}<label className="row small" style={{ gap: 6 }}><input type="checkbox" aria-label="New Search" checked={!!newSearchOn(s)} onChange={(e) => act.setNewSearch(e.target.checked)} />{newSearchOn(s) ? "On" : "Off"}</label></>} /><Row icon={<Glyph icon={s.paused ? "play" : "pause"} tint="var(--n600)" />} title="Pause Search & AI" meta="Nothing new starts. Tracking keeps running." right={<>{s.paused && <Status tone="warn">Paused</Status>}<button className="btn small" onClick={() => act.pauseAll(!s.paused)}>{s.paused ? "Resume" : "Pause"}</button></>} /></List>}
    </div>
  );
}
