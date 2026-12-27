"use client";
import { useEffect, useState } from "react";
import { Modal } from "@/components/shell";
import { post } from "@/components/outbound-agent";
import { ListScoreGate, type Score, type Fix } from "@/components/outbound-listscore";
import type { ReviewRow, Review } from "./types";

/** Review before sending (the second human review): pick the sequencer and campaign, read and edit each first line, untick any. */
export function SendReview({ tableId, only, score, onFix, fixBusy, onClose }: { tableId: string; only: string[] | null; score?: Score | null; onFix?: (f: Fix) => void; fixBusy?: boolean; onClose: (sent: boolean) => void }) {
  // Under 50 the first click names the weak part and offers its fix; the second click sends anyway.
  const low = !!score && score.score < 50;
  const [armed, setArmed] = useState(false);
  const [data, setData] = useState<Review | null>(null);
  const [app, setApp] = useState("");
  const [campaign, setCampaign] = useState("");
  const [lines, setLines] = useState<Record<string, string>>({});
  const [on, setOn] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    fetch(`/api/outbound/send?table_id=${tableId}`, { cache: "no-store" }).then((r) => r.json()).then((d: Review) => {
      const rows = only ? d.rows.filter((r) => only.includes(r.row_id)) : d.rows;
      const li = (d.li_rows ?? []).filter((r) => !only || only.includes(r.row_id));
      setData({ ...d, rows, li_rows: li });
      setLines(Object.fromEntries([...li, ...rows].map((r) => [r.row_id, r.first_line])));
      // Catch-all and other risky emails start unticked: one click includes them.
      setOn(new Set([...rows.filter((r) => r.email_status !== "risky"), ...li].map((r) => r.row_id)));
      const first = d.apps.find((a) => a.campaigns.length);
      if (first) { setApp(first.app); setCampaign(first.campaigns[0].id); }
    });
  }, [tableId, only]);
  const a = data?.apps.find((x) => x.app === app);
  const c = a?.campaigns.find((x) => x.id === campaign);
  // LinkedIn tools: HeyReach takes people with a LinkedIn link; lemlist an email or a LinkedIn link.
  const isLi = a?.kind === "linkedin";
  const list: (ReviewRow & { linkedin_url?: string })[] = !data ? [] : isLi ? (data.li_rows ?? []).filter((r) => app !== "heyreach" || !!r.linkedin_url) : data.rows;
  const picked = list.filter((r) => on.has(r.row_id));
  const n = picked.length;
  // Field check before sending: how many picked rows have each field the email uses.
  const has = (f: (r: ReviewRow) => string | undefined) => picked.filter((r) => String(f(r) ?? "").trim()).length;
  const fields: [string, number][] = isLi ? [["Name", has((r) => r.name)], ["First line", has((r) => lines[r.row_id])]] : [["Name", has((r) => r.name)], ["Title", has((r) => r.title)], ["Company", has((r) => r.company)], ["Email", has((r) => r.email)], ["First line", has((r) => lines[r.row_id])]];
  const noLine = n - (fields.find(([k]) => k === "First line")?.[1] ?? n);
  const noName = n - (fields.find(([k]) => k === "Name")?.[1] ?? n);
  const gaps = !!n && (noLine > 0 || noName > 0);
  const [warned, setWarned] = useState(false);
  useEffect(() => { setWarned(false); }, [n, noLine, noName, app]);
  async function go() {
    if (!a || !c) return;
    if (gaps && !warned) return setWarned(true);
    if (low && !armed) return setArmed(true);
    setBusy(true); setErr(null);
    const { ok, j } = await post(`/api/outbound/send`, { table_id: tableId, app, campaign: c, rows: list.filter((r) => on.has(r.row_id)).map((r) => ({ row_id: r.row_id, first_line: lines[r.row_id] ?? "" })) });
    setBusy(false);
    if (!ok) return setErr(j.error);
    onClose(true);
  }
  return (
    <Modal wide onClose={() => onClose(false)}>
      <div className="spread"><h2 style={{ margin: 0 }}>Review and send</h2><button className="btn ghost small" onClick={() => onClose(false)}>✕</button></div>
      {!data ? <div className="small dim">Loading…</div> : !data.apps.length ? (
        // No sending tool yet: what's ready, a way to connect, and a copy to paste anywhere.
        <div className="col" style={{ gap: 10 }}>
          <div className="small"><b>{data.rows.length} ready to send</b> <span className="dim">· connect a sending tool to send them from here</span></div>
          {data.rows.length > 0 && <div style={{ maxHeight: "40vh", overflow: "auto", border: "1px solid var(--border)", borderRadius: 12 }}>
            <table className="pl-list"><thead><tr><th>Contact</th><th>Email</th><th>First line</th></tr></thead>
              <tbody>{data.rows.map((r) => <tr key={r.row_id}><td><b>{r.name || <span className="dim">No name</span>}</b><div className="tiny dim">{[r.title, r.company].filter(Boolean).join(" · ")}</div></td><td className="small">{r.email}</td><td className="small">{r.first_line || <span className="dim">No first line</span>}</td></tr>)}</tbody></table></div>}
          <div className="row" style={{ gap: 8 }}>
            <a className="btn primary small" href="/outbound/connections#own">Connect a sending tool</a>
            {data.rows.length > 0 && <button className="btn small" onClick={() => { const esc = (v: any) => `"${String(v ?? "").replace(/"/g, '""')}"`; const csv = ["Name,Title,Company,Email,First line", ...data.rows.map((r) => [r.name, r.title, r.company, r.email, r.first_line].map(esc).join(","))].join("\n"); navigator.clipboard?.writeText(csv).then(() => setErr("Copied: paste into any sending tool or sheet"), () => setErr("Couldn't copy")); }}>Copy the {data.rows.length} rows</button>}
            <span className="small dim">Smartlead, Instantly, HeyReach or lemlist</span>
          </div>
          {err && <div className="small dim">{err}</div>}
        </div>
      ) : !data.rows.length && !(data.li_rows ?? []).length ? (
        <div className="small">Nothing ready to send: rows need an email{only ? " (in your selection)" : ""} and a first line, and not sent before.</div>
      ) : (
        <>
          <div className="row">
            <div className="row" style={{ gap: 4 }}>{data.apps.map((x) => <button key={x.app} className={`btn small ${app === x.app ? "on" : ""}`} onClick={() => { setApp(x.app); setCampaign(x.campaigns[0]?.id ?? ""); }}>{x.name}</button>)}</div>
            <select aria-label="Campaign" className="input" style={{ width: 280 }} value={campaign} onChange={(e) => setCampaign(e.target.value)}>
              {(a?.campaigns ?? []).map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
            </select>
            {a?.error && <span className="tiny" style={{ color: "var(--bad)" }}>{a.error}</span>}
          </div>
          {!isLi && (() => { const risky = list.filter((r) => r.email_status === "risky"); const off = risky.filter((r) => !on.has(r.row_id)).length;
            return risky.length > 0 && <div className="small" style={{ color: "var(--wn)" }}>{off ? `${off} catch-all or risky email${off === 1 ? "" : "s"} left out: they may bounce. ` : `${risky.length} catch-all or risky email${risky.length === 1 ? "" : "s"} included. `}
              <button className="linkbtn small" onClick={() => setOn((cur) => { const x = new Set(cur); risky.forEach((r) => (off ? x.add(r.row_id) : x.delete(r.row_id))); return x; })}>{off ? "Include them" : "Leave them out"}</button></div>; })()}
          <div style={{ maxHeight: "50vh", overflow: "auto", border: "1px solid var(--border)", borderRadius: 12 }}>
            <table className="pl-list">
              <thead><tr><th style={{ width: 30 }} /><th>Contact</th><th>{isLi ? (app === "heyreach" ? "LinkedIn" : "Email or LinkedIn") : "Email"}</th><th>First line</th></tr></thead>
              <tbody>
                {!list.length && <tr><td colSpan={4} className="small dim" style={{ padding: 16 }}>{isLi ? (app === "heyreach" ? "No one here has a LinkedIn link yet: add a LinkedIn URL column first." : "No one here has an email or LinkedIn link yet.") : "No one here has a found email yet."}</td></tr>}
                {list.map((r) => (
                  <tr key={r.row_id} style={{ opacity: on.has(r.row_id) ? 1 : 0.5 }}>
                    <td><input type="checkbox" checked={on.has(r.row_id)} onChange={() => setOn((s) => { const x = new Set(s); x.has(r.row_id) ? x.delete(r.row_id) : x.add(r.row_id); return x; })} /></td>
                    <td><b>{r.name || <span className="dim">No name</span>}</b><div className="tiny dim">{[r.title, r.company].filter(Boolean).join(" · ")}</div></td>
                    <td className="small">{isLi ? (r.linkedin_url ? <a href={r.linkedin_url} target="_blank" rel="noreferrer">{r.linkedin_url.replace(/^https?:\/\/(www\.)?linkedin\.com\/in\//, "in/").replace(/\/$/, "")}</a> : r.email) : r.email}{!isLi && r.email_status === "not checked" && <div className="tiny dim" title="From your file; not checked by an email check">not checked</div>}</td>
                    <td style={{ width: "45%" }}><textarea className="input small" aria-label="First line" rows={3} style={{ minHeight: 0 }} value={lines[r.row_id] ?? ""} onChange={(e) => setLines((l) => ({ ...l, [r.row_id]: e.target.value }))} /></td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {!!n && <div className="row tiny dim" aria-label="Field check" style={{ gap: 12 }}>{fields.map(([k, v]) => <span key={k} style={v < n ? { color: "var(--warn, #b45309)" } : undefined} title={v < n ? `${n - v} without ${k.toLowerCase()}` : undefined}>{k} {v}/{n}</span>)}</div>}
          {gaps && warned && <div className="row small" role="alert" style={{ gap: 8 }}><span>{[noName ? `${noName} without a name (no "Hi {name}")` : "", noLine ? `${noLine} with no first line` : ""].filter(Boolean).join(" · ")}.</span>{noLine > 0 && onFix && <button className="btn small" onClick={() => onFix({ kind: "open_add", label: "Add a first-line column", item: "ai" })}>Add a first-line column</button>}</div>}
          {err && <div className="small" style={{ color: "var(--bad)" }}>{err}</div>}
          {low && armed && score && <ListScoreGate s={score} busy={!!fixBusy} onFix={(f) => onFix?.(f)} />}
          <div className="spread"><span className="tiny dim">{isLi ? (app === "heyreach" ? "They join the campaign; HeyReach only takes people into a running campaign. The first line goes as {{first_line}}." : "They join the lemlist campaign; the first line goes as its icebreaker.") : "They start getting emails once the campaign is active."}</span><button className={`btn ${low && armed ? "" : "primary"}`} title={low ? `List score ${score!.score}: ${score!.parts.find((p) => p.id === score!.weakest)?.reason ?? "a weak list"}` : undefined} disabled={!n || !c || busy} onClick={go}>{busy ? "Sending…" : gaps && warned ? `Send ${n} anyway` : low && armed ? `Send ${n} anyway` : low ? `Send ${n} · list score ${score!.score}` : `Send ${n} to ${a?.name ?? ""}`}</button></div>
        </>
      )}
    </Modal>
  );
}
