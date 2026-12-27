"use client";
// After publishing: the Performance and History tabs.
import Link from "next/link";
import { fmt } from "@/components/shell";
import { act, helpers, useStore } from "@/lib/store";
import { ENGINES } from "@/lib/search-kit";
import { Empty } from "@/components/ui";
import { SearchCost } from "@/components/search-cost";
import type { Page } from "@/lib/types";

// ---------------------------------------------------------------------------------------------------------- Performance
export function Performance({ p }: { p: Page }) {
  const s = useStore(); const r = p.results; const sc = s.connections.searchConsole;
  if (!r) return <div className="card small sub">Tracking starts when the page is published. Rankings and AI citations are checked every Monday.</div>;
  if (!r.weeks.length) return <div className="card small sub">Published. The first check runs on Monday: Google position{sc ? ", clicks" : ""} and AI citations will show here then.</div>;
  const base = p.action === "improve" ? p.position : undefined;
  const last = r.weeks.at(-1)!;
  const words = p.keyword.split(" ").filter((w) => w.length > 4 && !/^contracts?$|^management$|^software$/.test(w));
  const mine = s.prompts.filter((q) => words.some((w) => q.text.toLowerCase().includes(w.slice(0, -1))));
  const max = Math.max(...r.weeks.map((w) => w.clicks), 1);
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="grid3">
        <div className="card"><div className="small dim">Google position this week</div><div style={{ fontSize: 24, fontWeight: 600 }}>#{last.position ?? "—"}</div><div className="tiny dim">{base ? `before the rewrite: #${base}` : `for “${p.keyword}”`}</div></div>
        <div className="card"><div className="small dim">Clicks last week</div>{sc ? <><div style={{ fontSize: 24, fontWeight: 600 }}>{last.clicks}</div><div className="tiny dim">{fmt(last.impressions)} impressions · from Search Console</div></> : <><div style={{ fontSize: 16, fontWeight: 600, marginTop: 8 }}>Not available</div><Link className="tiny" style={{ color: "var(--accent)" }} href="/search/settings?tab=integrations">Connect Search Console to see clicks →</Link></>}</div>
        <div className="card"><div className="small dim">{helpers.state().context?.company} cited on this topic</div><div style={{ fontSize: 24, fontWeight: 600 }}>{mine.length ? `${r.ai.filter((x) => mine.some((q) => q.id === x.promptId) && x.cited > 0).length}/${mine.length * 4}` : "—"}</div><div className="tiny dim">{mine.length ? `site-wide, not only this page · ${mine.length} question${mine.length > 1 ? "s" : ""} × ${ENGINES.length} assistants · before your first page: 0` : "No tracked question matches this page"}</div></div>
      </div>
      <div className="card"><h2>Week by week</h2>
        <table className="dt"><thead><tr><th>Week</th><th className="num">Position{base ? " (change vs before)" : ""}</th>{sc && <th className="num">Clicks</th>}{sc && <th className="num">Impressions</th>}<th /></tr></thead>
          <tbody>
            {base && <tr className="dim"><td>Before the rewrite</td><td className="num">#{base}</td>{sc && <td className="num">—</td>}{sc && <td className="num">—</td>}<td /></tr>}
            {r.weeks.map((w) => <tr key={w.week}><td>{w.week}{base && w.position && w.position > base ? <div className="tiny dim">A dip right after a big rewrite is normal while Google re-reads the page.</div> : null}</td><td className="num">{w.position ? `#${w.position}` : "—"}{base && w.position ? <span className="tiny" style={{ color: w.position < base ? "var(--good)" : "var(--warn)", marginLeft: 8 }}>{w.position < base ? `▲${base - w.position}` : w.position > base ? `▼${w.position - base}` : "="}</span> : null}</td>{sc && <td className="num">{w.clicks}</td>}{sc && <td className="num">{fmt(w.impressions)}</td>}<td style={{ width: "40%" }}>{sc && <div className="bar"><i style={{ width: `${(w.clicks / max) * 100}%` }} /></div>}</td></tr>)}
          </tbody></table>
      </div>
      {mine.length > 0 && <div className="card"><h2>Your tracked questions on this topic</h2><div className="tiny dim">Latest Monday check. Each question asked 3 times per assistant: “cited 2/3” = in 2 of 3 answers.</div>
        <table className="dt"><thead><tr><th>Question</th>{ENGINES.map((e) => <th key={e}>{e}</th>)}</tr></thead>
          <tbody>{mine.map((q) => <tr key={q.id}><td className="small">{q.text}</td>{ENGINES.map((e) => { const a = r.ai.find((x) => x.promptId === q.id && x.engine === e); return <td key={e} className="small">{a?.cited ? <span className="tag good">cited {a.cited}/3</span> : <span className="dim">cites {a?.who ?? "—"}</span>}</td>; })}</tr>)}</tbody></table>
        <div className="tiny dim" style={{ marginTop: 8 }}>All tracked questions are in <Link href="/ai/overview" style={{ color: "var(--accent)" }}>AI visibility</Link>.</div>
      </div>}
      <div className="nextbox"><span className="small">We suggest a refresh automatically if it slips or stalls on page 2. You'd review the changes like a draft.</span><button className="btn small" title="Reads the top 10 again, then a new outline and draft for your review" onClick={() => act.refreshPage(p.id)}>Refresh it now<SearchCost /></button></div>
    </div>
  );
}

export function History({ p }: { p: Page }) {
  return (
    <div className="grid2" style={{ alignItems: "start" }}>
      <div className="card"><h2>Activity</h2>{p.log.map((l, i) => <div key={i} className="spread small" style={{ padding: "8px 0", borderTop: "1px solid var(--line)" }}><span>{l.text}</span><span className="dim">{l.at}</span></div>)}</div>
      <div className="card"><h2>Versions</h2>{p.versions.length === 0 && <Empty icon="pen" title="No drafts yet" text="Your AI's first draft appears here." />}{p.versions.slice().reverse().map((v) => <div key={v.v} className="spread small" style={{ padding: "8px 0", borderTop: "1px solid var(--line)" }}><span>Version {v.v} · {v.by === "you" ? "you" : "your AI"} · {v.at}</span>{v.v !== p.versions.length && p.state === "review" && <button className="btn ghost small" onClick={() => act.restoreVersion(p.id, v.v)}>Restore</button>}</div>)}
        {p.flags.filter((f) => f.state === "dismissed").map((f) => <div key={f.id} className="tiny dim" style={{ marginTop: 8 }}>Ignored “{f.kind}”: {f.reason}</div>)}</div>
    </div>
  );
}
