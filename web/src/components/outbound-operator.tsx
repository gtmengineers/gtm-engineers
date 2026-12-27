"use client";
// Operator view, for our team only, never in a client's menu: every client with its credits (granted, used, left), live
// plays, cells on hold or failing; grant credits and make keys here.
import { useCallback, useEffect, useState } from "react";
import Link from "next/link";
import { post } from "@/components/outbound-agent";
import { Mark } from "@/components/tool-logo";
import { cents } from "@/lib/money";

type Client = { id: string; name: string; credits: { monthly: number; granted: number; used: number; held: number; left: number }; live_plays: number; on_hold: number; failing: number; plays: { id: string; name: string; status: string; version: number }[] };

type Req = { id: string; client: string; agent: "outbound" | "abm"; text: string; by_email: string | null; status: "open" | "building" | "done"; created_at: string; play_id: string | null; play_name: string | null; plays: { id: string; name: string }[] };
const REQ_TONE: Record<Req["status"], string> = { open: "var(--warn)", building: "var(--accent)", done: "var(--ok, #0f6b4a)" };

/** Play requests: customers ask, our team builds and pushes the play to their Ready plays. */
function PlayRequests({ rows, act }: { rows: Req[]; act: (body: any) => Promise<any> }) {
  const open = rows.filter((r) => r.status !== "done").length;
  return (
    <div className="card col" style={{ gap: 8, background: "#fff" }}>
      <div className="spread"><b>Play requests <span className="dim" style={{ fontWeight: 400 }}>{open ? `${open} to build` : ""}</span></b></div>
      {!rows.length ? <span className="small dim">No requests yet.</span> : (
        <table className="pl-list">
          <thead><tr><th>Client</th><th>Where</th><th>Asked for</th><th>When</th><th>Status</th><th>Play</th></tr></thead>
          <tbody>{rows.map((r) => (
            <tr key={r.id}>
              <td className="small"><b>{r.client}</b>{r.by_email && <div className="tiny dim">{r.by_email}</div>}</td>
              <td className="small">{r.agent === "abm" ? "ABM" : "Outbound"}</td>
              <td className="small" style={{ maxWidth: 420, whiteSpace: "pre-wrap" }}>{r.text}</td>
              <td className="tiny dim">{new Date(r.created_at).toLocaleDateString("en-US", { month: "short", day: "numeric" })}</td>
              <td><select className="input" style={{ color: REQ_TONE[r.status], width: 110 }} aria-label="Status" value={r.status} onChange={(e) => act({ action: "request_status", id: r.id, status: e.target.value })}>
                <option value="open">Open</option><option value="building">Building</option><option value="done">Done</option></select></td>
              <td>{r.plays.length ? <select className="input" style={{ width: 180 }} aria-label="The play that answers it" title={`The play that answers it, from their ${r.agent === "abm" ? "ABM" : "Outbound"} plays: the customer gets a link`} value={r.play_id ?? ""} onChange={(e) => act({ action: "request_status", id: r.id, status: r.status, play_id: e.target.value || null })}>
                <option value="">Pick the play…</option>{r.plays.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select> : <span className="tiny dim">{r.agent === "abm" ? "No ABM plays yet" : "No plays yet"}</span>}</td>
            </tr>))}</tbody>
        </table>)}
    </div>
  );
}

export function OperatorView() {
  const [d, setD] = useState<{ signed_in: boolean; operator?: { name: string; owner: boolean }; clients?: Client[]; requests?: Req[] } | null>(null);
  const [key, setKey] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [newKey, setNewKey] = useState<string | null>(null);
  // Edits happen in place, not in browser prompts.
  const [grant, setGrant] = useState<{ id: string; kind: "topup" | "monthly"; n: string } | null>(null);
  const [keyForm, setKeyForm] = useState<{ name: string; all: boolean } | null>(null);
  const load = useCallback(async () => setD(await (await fetch("/api/outbound/operator", { cache: "no-store" })).json()), []);
  useEffect(() => { load(); }, [load]);
  const act = async (body: any) => { setErr(null); const { ok, j } = await post("/api/outbound/operator", body); if (!ok) setErr(j.error); else load(); return ok ? j : null; };
  if (!d) return <div className="small dim">Loading…</div>;
  if (!d.signed_in) return (
    // Same centered layout as setup and Join.
    <div className="opsign">
      <Mark size={28} />
      <h1>Operator sign-in</h1>
      <span className="small dim">For your team and partner agencies. Paste the operator key you were given.</span>
      <input className="input mono" type="password" aria-label="Operator key" value={key} placeholder="op_…" onChange={(e) => setKey(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") act({ action: "sign_in", key }); }} />
      <button className="btn primary" disabled={!key} onClick={() => act({ action: "sign_in", key })}>Sign in</button>
      {err && <span className="small" role="alert" style={{ color: "var(--bad)" }}>{err}</span>}
    </div>
  );
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="spread"><div><div className="tiny dim">Operator · {d.operator?.name}</div><h1 style={{ margin: "2px 0" }}>Clients</h1></div><button className="btn small" onClick={() => act({ action: "sign_out" })}>Sign out</button></div>
      {err && <div className="small" style={{ color: "var(--bad)" }}>{err}</div>}
      <table className="pl-list" style={{ background: "#fff" }}>
        <thead><tr><th>Client</th><th>Wallet this month</th><th>Live plays</th><th>On hold</th><th>Failing (7 days)</th>{d.operator?.owner && <th>Wallet</th>}</tr></thead>
        <tbody>{(d.clients ?? []).map((c) => (
          <tr key={c.id}>
            <td><b>{c.name}</b><div className="tiny dim">{c.plays.slice(0, 4).map((p) => <Link key={p.id} href={`/outbound/plays/${p.id}`} style={{ marginRight: 8, color: "var(--accent)" }}>{p.name}{p.status === "live" ? ` v${p.version}` : " (draft)"}</Link>)}</div></td>
            <td className="small"><b>{cents(c.credits.left)}</b> left · {cents(c.credits.used)} used of {cents(c.credits.granted)}<div className="tiny dim">{cents(c.credits.monthly)} a month{c.credits.held ? ` · ${cents(c.credits.held)} held for runs` : ""}</div></td>
            <td className="mono">{c.live_plays}</td>
            <td className="mono" style={{ color: c.on_hold ? "var(--warn)" : undefined }}>{c.on_hold}</td>
            <td className="mono" style={{ color: c.failing ? "var(--bad)" : undefined }}>{c.failing}</td>
            {d.operator?.owner && <td><div className="row" style={{ gap: 4 }}>
              {grant?.id === c.id ? <>
                <input className="input" style={{ width: 90 }} type="number" min={0.01} step={0.01} autoFocus aria-label={grant.kind === "topup" ? "Dollars to add" : "Dollars a month"} value={grant.n} onChange={(e) => setGrant({ ...grant, n: e.target.value })} />
                <button className="btn small primary" disabled={!Number(grant.n)} onClick={() => { act({ action: "grant", client_id: c.id, credits: Math.round(Number(grant.n) * 100), kind: grant.kind }); setGrant(null); }}>{grant.kind === "topup" ? "Add money" : "Set monthly"}</button>
                <button className="btn ghost small" onClick={() => setGrant(null)}>Cancel</button>
              </> : <>
                <button className="btn small" onClick={() => setGrant({ id: c.id, kind: "topup", n: "10" })}>Top up</button>
                <button className="btn ghost small" onClick={() => setGrant({ id: c.id, kind: "monthly", n: String(c.credits.monthly / 100) })}>Monthly</button>
              </>}
            </div></td>}
          </tr>
        ))}</tbody>
      </table>
      <PlayRequests rows={d.requests ?? []} act={act} />
      <div className="card col" style={{ gap: 8, background: "#fff" }}>
        <b>Build from Claude Code</b>
        <span className="small">Builders work in Claude Code with their operator key: pick a client, create and edit plays step by step, see the cost before and after every run, trace any record, save steps to reuse, export everything.</span>
        <code className="small mono" style={{ background: "var(--oat100)", padding: 8, borderRadius: 8 }}>claude mcp add gtm-engineers -e DATABASE_URL=… -e OPERATOR_KEY=op_… -- npx tsx pipeline/mcp.ts</code>
        {d.operator?.owner && (
          <div className="row">
            {keyForm === null ? <button className="btn small" onClick={() => setKeyForm({ name: "", all: false })}>New operator key</button> : <>
              <input className="input" style={{ width: 200 }} autoFocus aria-label="Who the key is for" placeholder="Person or agency" value={keyForm.name} onChange={(e) => setKeyForm({ ...keyForm, name: e.target.value })} />
              <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={keyForm.all} onChange={(e) => setKeyForm({ ...keyForm, all: e.target.checked })} />Can reach every client</label>
              <button className="btn small primary" disabled={!keyForm.name.trim()} onClick={async () => { const j = await act({ action: "create_operator", name: keyForm.name.trim(), all_clients: keyForm.all }); setKeyForm(null); if (j) setNewKey(j.key); }}>Create key</button>
              <button className="btn ghost small" onClick={() => setKeyForm(null)}>Cancel</button>
            </>}
            {newKey && <span className="small">Key (shown once): <span className="mono">{newKey}</span> <button className="btn ghost small" onClick={() => navigator.clipboard.writeText(newKey)}>Copy</button></span>}
          </div>
        )}
      </div>
    </div>
  );
}
