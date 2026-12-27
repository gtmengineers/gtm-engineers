"use client";
import { everyVisible } from "@/lib/poll";
// Activity: three tiles; Schedules as cards with controls (on/off, when, skip next, run now); then What ran, one line
// per run with its own filters (why it ran, agent). One load; filters apply on the spot; a quiet refresh every 30 s
// never blanks the page.
import { useEffect, useMemo, useState } from "react";
import { Shell } from "@/components/shell";
import { Empty, PageHeader, Section, SkelTable, Stat, Stats } from "@/components/ui";
import { Schedules } from "@/components/schedules";
import { cents } from "@/lib/money";
import { walletOn } from "@/lib/mode";

type Row = { id: string; at: string; agent: string; agentLabel: string; action?: string; label: string; units: number; unit: string; why: string; note: string; credits?: number; status: "running" | "done" };
type Next = { when: string; label: string; why: string; agent: string; credits?: number };
type Data = { numbers: boolean; rows: Row[]; upcoming: Next[]; month: { used?: number; left?: number; allowance?: number } };

const WHY: Record<string, [string, string]> = {
  setup: ["New", "mute"], monthly: ["Monthly", "mute"], weekly: ["Weekly", "mute"], triggered: ["Triggered", "warn"], asked: ["You asked", "acc"],
  auto: ["Approved automatically", "acc"],
};
const HOVER: Record<string, string> = {
  setup: "First read of something new: a new workspace, competitor or market",
  monthly: "The monthly refresh, first Monday of the month",
  weekly: "The Monday check",
  triggered: "Something changed, e.g. a competitor's page moved above yours",
  asked: "Someone on your team, or Ask AI on your say-so",
  auto: "A plan's “Spend up to $X a month without asking” approved it, within that amount",
};
const AGENT: Record<string, [string, string]> = {
  search: ["Search & AI", "var(--ag-search)"], social: ["LinkedIn", "var(--ag-social)"], outbound: ["Outbound", "var(--ag-outbound)"], newsletter: ["Newsletter", "var(--ag-newsletter)"],
  creatives: ["Creatives", "var(--ag-creatives)"], workspace: ["Workspace", "var(--n400)"], competitors: ["Competitors", "var(--n400)"], swipe: ["Swipe files", "var(--n400)"], brain: ["Brain", "var(--n400)"],
};
const KINDS = [["", "All"], ["weekly", "Weekly"], ["monthly", "Monthly"], ["setup", "New"], ["triggered", "Triggered"], ["asked", "You asked"]] as const;
const COUNTED = new Set(["keyword", "page", "prompt", "row", "company", "check", "competitor", "search", "person", "account", "lookup", "email", "profile", "post", "picture", "issue"]);
const PLURAL: Record<string, string> = { person: "people", company: "companies", search: "searches" };
const n = (v: number) => Math.round(v).toLocaleString("en-US");
const units = (v: number, u: string) => `${n(v)} ${v === 1 ? u : PLURAL[u] ?? `${u}s`}`;
/** Runs of the same thing, for the same reason, each within 10 minutes of the next, read as one line with a count and
 *  the costs added up; it opens to show each run. */
type Group = { key: string; rows: Row[]; at: string; units: number; credits?: number; running: boolean; note: string };
const GAP = 10 * 60_000;
function group(rows: Row[]): Group[] {
  const out: Group[] = [];
  for (const r of rows) {
    const k = [r.agent, r.action ?? "", r.label, whyOf(r.why), r.status].join("|");
    const g = out[out.length - 1];
    const last = g?.rows[g.rows.length - 1];
    if (g && g.key.startsWith(k + "#") && last && Math.abs(new Date(last.at).getTime() - new Date(r.at).getTime()) <= GAP) {
      g.rows.push(r); g.units += r.units || 1;
      if (r.credits !== undefined) g.credits = (g.credits ?? 0) + r.credits;
      if (g.note !== r.note) g.note = "";
      continue;
    }
    out.push({ key: `${k}#${r.id}`, rows: [r], at: r.at, units: r.units || 1, credits: r.credits, running: r.status === "running", note: r.note });
  }
  return out;
}
const time = (iso: string) => new Date(iso).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" });
const day = (iso: string) => new Date(iso).toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });
function when(iso: string) {
  const d = new Date(iso), now = new Date();
  const days = Math.round((new Date(d.toDateString()).getTime() - new Date(now.toDateString()).getTime()) / 864e5);
  if (days === 0) return `Today ${time(iso)}`;
  if (days === 1) return `Tomorrow ${time(iso)}`;
  if (days === -1) return `Yesterday ${time(iso)}`;
  return `${day(iso)} · ${time(iso)}`;
}
const whyOf = (w: string) => (WHY[w] ? w : "asked");
const Why = ({ w }: { w: string }) => { const [l, tone] = WHY[whyOf(w)]!; return <span className={`tag ${tone}`} title={HOVER[whyOf(w)]}>{l}</span>; };
const Agent = ({ a }: { a: string }) => { const [l, c] = AGENT[a] ?? [a, "var(--n400)"]; return <span className="actagent"><i style={{ background: c }} />{l}</span>; };

export default function Activity() {
  const [why, setWhy] = useState("");
  const [agent, setAgent] = useState("");
  const [d, setD] = useState<Data | null>(null);
  const [err, setErr] = useState("");
  const [tick, setTick] = useState(0);
  const reload = () => setTick((t) => t + 1);
  useEffect(() => {
    let on = true; let had = false;
    const load = () => fetch("/api/activity", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((x) => { if (on) { had = true; setD(x); setErr(""); } }).catch(() => { if (on && !had) setErr("Couldn't load Activity. Try again in a moment."); });
    void load();
    const stopPoll = everyVisible(load, 30_000);
    return () => { on = false; stopPoll(); };
  }, [tick]);
  const keep = (w: string, a: string) => (!why || whyOf(w) === why) && (!agent || a === agent);
  const rows = useMemo(() => (d?.rows ?? []).filter((r) => keep(r.why, r.agent)), [d, why, agent]);   // eslint-disable-line react-hooks/exhaustive-deps
  const groups = useMemo(() => group(rows), [rows]);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const agents = useMemo(() => [...new Set([...(d?.rows ?? []).map((r) => r.agent), ...(d?.upcoming ?? []).map((x) => x.agent)])], [d]);
  const soon = d?.upcoming.reduce((a, x) => a + (x.credits ?? 0), 0) ?? 0;
  const cr = (v?: number) => (v === undefined ? null : v === 0 ? <span className="dim">$0</span> : cents(v));

  return (
    <Shell>
      <PageHeader title="Activity" sub="What's scheduled, what ran, and what it cost" />
      {err && !d ? <Empty title="Activity didn't load" text={err} /> : !d ? <SkelTable rows={8} cols={5} /> : <div className="actpage">
        {d.numbers && (
          <Stats>
            <Stat label="Spent this month" value={cents(d.month.used ?? 0)} note="at cost" />
            {walletOn() && <Stat label="In your wallet" value={cents(d.month.left ?? 0)} note="left to spend" />}
            {/* Shown only when runs are due. */}
            {d.upcoming.length > 0 && <Stat label="Coming up" value={n(d.upcoming.length)} note={`run${d.upcoming.length === 1 ? "" : "s"} · about ${cents(soon)}`} />}
          </Stats>
        )}


        <Section title="What ran" action={<span className="tiny dim">{n(rows.length)} run{rows.length === 1 ? "" : "s"}</span>}>
          <div className="actfilters">
            <div className="seg" role="group" aria-label="Why it ran">
              {KINDS.map(([k, l]) => <button key={k} className={why === k ? "on" : ""} aria-pressed={why === k} onClick={() => setWhy(k)}>{l}</button>)}
            </div>
            {agents.length > 1 && <div className="seg" role="group" aria-label="Agent">
              <button className={!agent ? "on" : ""} aria-pressed={!agent} onClick={() => setAgent("")}>All agents</button>
              {agents.map((a) => <button key={a} className={agent === a ? "on" : ""} aria-pressed={agent === a} onClick={() => setAgent(a)}>{AGENT[a]?.[0] ?? a}</button>)}
            </div>}
          </div>
          {rows.length === 0 ? <div className="small dim">{why || agent ? "Nothing of this kind has run yet." : "Nothing has run yet. Research, checks and refreshes show up here as they happen."}</div> : (
            <div className="acttbl"><table className="dt">
              <colgroup><col style={{ width: 168 }} /><col /><col style={{ width: 140 }} /><col style={{ width: 104 }} /><col className="actfound" /><col style={{ width: 80 }} /></colgroup>
              <thead><tr><th>When</th><th>What ran</th><th>Agent</th><th>Why</th><th>What it found</th>{d.numbers && <th className="num">Cost</th>}</tr></thead>
              <tbody>{groups.map((g) => {
                const r = g.rows[0]!; const many = g.rows.length > 1; const isOpen = !!open[g.key];
                const counted = COUNTED.has(r.unit);
                const count = many ? (counted ? units(g.units, r.unit) : `${n(g.rows.length)} runs`) : r.units > 1 && counted ? units(r.units, r.unit) : "";
                return [
                  <tr key={g.key} className={many ? "actgrp" : undefined}>
                    <td>{when(g.at)}</td>
                    <td>{many
                      ? <button type="button" className="actgrpbtn" aria-expanded={isOpen} onClick={() => setOpen((o) => ({ ...o, [g.key]: !isOpen }))} title={isOpen ? "Hide each run" : "Show each run"}>
                          <span className={`actchev ${isOpen ? "on" : ""}`} aria-hidden>›</span><b>{r.label}</b><span className="dim"> · {count}</span></button>
                      : <span className="actsolo"><b>{r.label}</b>{count ? <span className="dim"> · {count}</span> : null}</span>}</td>
                    <td><Agent a={r.agent} /></td>
                    <td><Why w={r.why} /></td>
                    <td className="actnote" title={g.note || undefined}>{g.running ? <span className="dim">Running…</span> : g.note || <span className="dim">–</span>}</td>
                    {d.numbers && <td className="num">{g.running ? <span className="dim" title="Held while it runs; the real figure replaces it">{cr(g.credits)}</span> : cr(g.credits)}</td>}
                  </tr>,
                  ...(many && isOpen ? g.rows.map((x) => (
                    <tr key={x.id} className="actsub">
                      <td className="dim">{time(x.at)}</td>
                      <td className="dim">{r.label}{x.units > 1 && counted ? ` · ${units(x.units, x.unit)}` : ""}</td>
                      <td /><td />
                      <td className="actnote" title={x.note || undefined}>{x.status === "running" ? <span className="dim">Running…</span> : x.note || <span className="dim">–</span>}</td>
                      {d.numbers && <td className="num dim">{cr(x.credits)}</td>}
                    </tr>)) : []),
                ];
              })}</tbody>
            </table></div>
          )}
        </Section>
        {/* What ran comes first; the schedules that make it run follow. */}
        <section className="sec" id="schedules"><Schedules onChange={() => void reload()} /></section>
        {d.numbers && <div className="tiny dim">Writing runs on your own Claude and costs $0.</div>}
      </div>}
    </Shell>
  );
}
