"use client";
// All tools: one place to see everything the app does: every screen of every agent, and every data tool with
// what it's for and where its results go. A big search and agent chips across the top (no side rail); each agent is a
// section in its own colour: its screens as tiles, then its data tools as cards. Screens open where they live; a data
// tool opens in its agent's More tools (or the screen that does its job).
import Link from "next/link";
import { useEffect, useMemo, useState } from "react";
import { Shell } from "@/components/shell";
import { Icon } from "@/components/icons";
import { ToolLogo } from "@/components/tool-logo";
import { AgentMark } from "@/components/agent-mark";
import { SCREENS } from "@/lib/everything";
import { TOOLS_HREF } from "@/components/tool-results";
import { fill, type Job } from "@/pipeline/tools/jobs";
import { about } from "@/lib/money";

type T = { id: string; agent: string; name: string; group: string; logo: string | null; credits: number; job: Job | null };
const OPENS: Record<string, string> = { table: "Opens as a table", list: "Results page", cards: "Picture cards", answer: "One answer", column: "Runs on your tables", screen: "" };
const TINT: Record<string, string> = { workspace: "var(--acc)", outbound: "var(--ag-outbound)", search: "var(--ag-search)", social: "var(--ag-social)", creatives: "var(--ag-creatives)", pr: "var(--ag-pr)", abm: "var(--ag-abm)", newsletter: "var(--ag-newsletter)" };
const HOME: Record<string, string> = { workspace: "/home", outbound: "/outbound", search: "/search", social: "/social", creatives: "/creatives", pr: "/pr", abm: "/abm", newsletter: "/newsletter" };

export default function AllTools() { return <Shell><Body /></Shell>; }

function Body() {
  const [tools, setTools] = useState<T[] | null>(null); const [q, setQ] = useState(""); const [agent, setAgent] = useState("all");
  useEffect(() => { fetch("/api/tools", { cache: "no-store" }).then((r) => r.json()).then((j) => setTools(j.tools ?? [])).catch(() => setTools([])); }, []);
  const words = q.toLowerCase().split(/\s+/).filter(Boolean);
  const hit = (text: string) => words.every((w) => text.toLowerCase().includes(w));
  // Tools a screen already does (Find companies, Keyword ideas…) are that screen's tile, not a second card.
  const all = useMemo(() => SCREENS.map((a) => ({ ...a, tools: (tools ?? []).filter((t) => t.agent === a.id && !t.job?.hide) })), [tools]);
  const sections = all.filter((a) => agent === "all" || a.id === agent).map((a) => ({
    ...a, screens: a.screens.filter((s) => hit(`${s.name} ${s.about} ${a.agent}`)), tools: a.tools.filter((t) => hit(`${t.name} ${t.job?.why ?? ""} ${t.group} ${a.agent}`)),
  })).filter((a) => a.screens.length || a.tools.length);
  const total = all.reduce((n, a) => n + a.screens.length + a.tools.length, 0);
  const found = sections.reduce((n, a) => n + a.screens.length + a.tools.length, 0);
  const open = (t: T) => (t.job?.opens === "screen" && t.job.screen ? fill(t.job.screen.href, {}) : `${TOOLS_HREF[t.agent] ?? "/tools/more"}?tool=${t.id}`);
  return (
    <div className="al">
      <header className="al-hero">
        <h1>Everything your agents can do</h1>
        <p className="dim">{SCREENS.reduce((n, a) => n + a.screens.length, 0)} screens and {tools ? tools.filter((t) => !t.job?.hide).length : "…"} data tools, across every agent</p>
        <label className="al-search"><Icon name="search" size={18} /><input autoFocus aria-label="Search screens and tools" placeholder="What do you want to do? Tech stack, podcasts, who engaged, keyword…" value={q} onChange={(e) => setQ(e.target.value)} />{q && <span className="tiny dim">{found} found</span>}</label>
        <div className="al-chips" role="tablist" aria-label="Agents">
          <button role="tab" aria-selected={agent === "all"} className={agent === "all" ? "on" : ""} onClick={() => setAgent("all")}><Icon name="grid" size={14} />Everything<span>{total}</span></button>
          {all.map((a) => <button key={a.id} role="tab" aria-selected={agent === a.id} className={agent === a.id ? "on" : ""} style={{ ["--tint" as string]: TINT[a.id] }} onClick={() => setAgent(a.id)}>
            {a.id === "workspace" ? <Icon name="home" size={14} /> : <AgentMark agent={a.id} size={16} />}{a.agent}<span>{a.screens.length + a.tools.length}</span></button>)}
        </div>
      </header>
      {sections.map((a) => (
        <section key={a.id} className="al-sec" style={{ ["--tint" as string]: TINT[a.id] }}>
          <div className="al-sechead">
            <span className="row" style={{ gap: 10 }}>{a.id === "workspace" ? <span className="al-wsmark"><Icon name="home" size={16} /></span> : <AgentMark agent={a.id} size={30} />}<h2>{a.agent}</h2>
              <span className="tiny dim">{a.screens.length} {a.screens.length === 1 ? "screen" : "screens"}{a.tools.length ? ` · ${a.tools.length} data tools` : ""}</span></span>
            <Link className="lnk small" href={HOME[a.id] ?? "/home"}>Open {a.agent} <Icon name="chevron" size={12} /></Link>
          </div>
          {a.screens.length > 0 && <div className="al-tiles">{a.screens.map((s) => (
            <Link key={s.href + s.name} href={s.href} className="al-tile">
              <span className="al-ic"><Icon name={s.icon ?? "layers"} size={16} /></span>
              <span className="col" style={{ gap: 2, minWidth: 0 }}><b>{s.name}</b><span className="tiny dim">{s.about}</span></span>
            </Link>))}</div>}
          {a.tools.length > 0 && <>
            <div className="al-sub">Data tools <span className="dim">· in {a.agent} › More tools</span></div>
            <div className="al-tools">{a.tools.map((t) => (
              <Link key={t.id} href={open(t)} className="al-tool">
                <span className="row" style={{ gap: 8, minWidth: 0, flexWrap: "nowrap", alignItems: "flex-start" }}>{t.logo ? <ToolLogo name={t.logo} size={20} /> : <span className="al-ic sm"><Icon name="zap" size={12} /></span>}<b className="small" style={{ minWidth: 0 }}>{t.name}</b></span>
                <span className="tiny dim al-why">{t.job?.why}</span>
                <span className="al-foot"><span>{t.job?.opens === "screen" ? `Opens ${t.job.screen?.label}` : OPENS[t.job?.opens ?? ""] ?? ""}{t.job?.later ? " · less used" : ""}</span><span>{about(t.credits)}</span></span>
              </Link>))}</div>
          </>}
        </section>))}
      {tools && !sections.length && <p className="small dim" style={{ textAlign: "center", padding: 40 }}>Nothing matches “{q}”. Try fewer words.</p>}
    </div>
  );
}
