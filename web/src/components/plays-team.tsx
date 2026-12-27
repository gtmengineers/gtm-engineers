"use client";
// Plays are built by us. Customers switch on what our team built and ask for new ones; our team (staff, or
// an operator signed in with their key) builds. Shared by Outbound › Plays and ABM › Plays:
// - usePlaysWho(): may this person build plays (and, in the demo, switch views)
// - <ViewSwitch />: the demo's Customer / Team switch
// - <AskForPlay />: the Assistant, prefilled; sending saves a play request for our team
// - <PlayRequests />: the company's asks, one compact row each, with their status
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { Modal } from "@/components/shell";
import { Status } from "@/components/ui";
import { post } from "@/components/outbound-agent";

type Who = { builder: boolean; canSwitch: boolean };
let who: Who | null = null; let loading = false;
const subs = new Set<() => void>();
const subscribe = (f: () => void) => { subs.add(f); return () => subs.delete(f); };
async function loadWho() {
  if (loading) return; loading = true;
  try { const r = await fetch("/api/plays/who", { cache: "no-store" }); who = r.ok ? await r.json() : { builder: false, canSwitch: false }; }
  catch { who = { builder: false, canSwitch: false }; }   // offline demo: a customer
  loading = false; subs.forEach((f) => f());
}
/** null while loading; then { builder, canSwitch }. Customers are the default. */
export function usePlaysWho(): Who | null {
  const v = useSyncExternalStore(subscribe, () => who, () => null);
  useEffect(() => { if (!who) void loadWho(); }, []);
  return v;
}

/** The demo's view switch: see the Plays screens as a customer or as our team. */
export function ViewSwitch() {
  const w = usePlaysWho();
  if (!w?.canSwitch) return null;
  const set = async (team: boolean) => { await post("/api/plays/who", { team }); who = null; await loadWho(); };
  return (
    <span className="chips" title="Demo only: customers switch plays on and ask for new ones; our team builds them">
      <button className={!w.builder ? "on" : ""} onClick={() => set(false)}>Customer view</button>
      <button className={w.builder ? "on" : ""} onClick={() => set(true)}>Team view</button>
    </span>
  );
}

export type PlayRequest = { id: string; text: string; status: "open" | "building" | "done"; created_at: string; agent?: "outbound" | "abm"; play_id?: string | null };
const LABEL: Record<PlayRequest["status"], [string, "warn" | "acc" | "good"]> = { open: ["Asked", "warn"], building: ["Building", "acc"], done: ["Ready", "good"] };

export function usePlayRequests(agent: "outbound" | "abm") {
  const [rows, setRows] = useState<PlayRequest[]>([]);
  const load = useCallback(async () => { try { const r = await fetch(`/api/plays/requests?agent=${agent}`, { cache: "no-store" }); if (r.ok) setRows(await r.json()); } catch { /* offline demo */ } }, [agent]);
  useEffect(() => { load(); }, [load]);
  return { rows, load };
}

/** The company's asks, one row each: what they asked for, when, and where it is. */
export function PlayRequests({ rows }: { rows: PlayRequest[] }) {
  if (!rows.length) return null;
  return (
    <div className="tcard" style={{ marginBottom: 16 }}>
      <table className="dt ah">
        <thead><tr><th>Asked for</th><th style={{ width: 90 }}>When</th><th style={{ width: 110 }}>Status</th></tr></thead>
        <tbody>{rows.slice(0, 5).map((r) => (
          <tr key={r.id}>
            <td title={r.text}><span style={{ display: "block", maxWidth: 640, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{r.text}</span></td>
            <td className="sub">{new Date(r.created_at).toLocaleDateString("en-US", { month: "short", day: "numeric" })}</td>
            <td title={r.status === "done" ? "In Ready plays" : r.status === "building" ? "Your GTM Engineers team is building it" : "With your GTM Engineers team"}>{r.status === "done" && (r.play_id || r.agent === "abm")
              ? <a href={r.agent === "abm" ? (r.play_id ? `/abm/plays/${encodeURIComponent(r.play_id)}` : "/abm/plays") : `/outbound/plays/${r.play_id}`} title="Open the play"><Status tone="good">Ready · open</Status></a>
              : <Status tone={LABEL[r.status][1]}>{LABEL[r.status][0]}</Status>}</td>
          </tr>))}</tbody>
      </table>
    </div>
  );
}

/** Ask for a play: the Assistant, prefilled. Sending saves a request; our team builds it and it lands in Ready plays. */
export function AskForPlay({ agent, prefill, onClose, onSent }: { agent: "outbound" | "abm"; prefill?: string; onClose: () => void; onSent?: () => void }) {
  const [draft, setDraft] = useState(prefill ?? "A play that ");
  const [sent, setSent] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const ref = useRef<HTMLTextAreaElement>(null);
  useEffect(() => { const el = ref.current; if (el) { el.focus(); el.setSelectionRange(el.value.length, el.value.length); } }, []);
  const send = async () => {
    const text = draft.trim(); if (!text || busy) return;
    setBusy(true); setErr(null);
    const { ok, j } = await post("/api/plays/requests", { agent, text }).catch(() => ({ ok: false, j: { error: "Couldn't reach the server" } }));
    setBusy(false);
    if (!ok) { setErr(j.error ?? "Couldn't send it"); return; }
    setSent(text); setDraft(""); onSent?.();
  };
  return (
    <Modal onClose={onClose}>
      <div className="col" style={{ gap: 12, minHeight: 300 }}>
        <div className="spread"><b>Assistant</b><button className="btn ghost small" aria-label="Close" onClick={onClose}>✕</button></div>
        <div className="pl-feed" style={{ padding: 0 }}>
          <div>What should the play do? Who it&apos;s for, when it starts, what happens.</div>
          {sent && <div className="pl-you">{sent}</div>}
          {sent && <div>Sent to your GTM Engineers team. It shows up in Ready plays once it&apos;s built.</div>}
          {err && <div className="pl-act err">{err}</div>}
        </div>
        {!sent ? <div className="col" style={{ gap: 8 }}>
          <textarea ref={ref} className="input" rows={4} aria-label="The play you want" value={draft} onChange={(e) => setDraft(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) send(); }} />
          <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn ghost" onClick={onClose}>Cancel</button><button className="btn primary" disabled={busy || draft.trim().length < 8} onClick={send}>{busy ? "Sending…" : "Send request"}</button></div>
        </div> : <div className="row" style={{ justifyContent: "flex-end", gap: 8 }}><button className="btn" onClick={() => { setSent(null); setDraft("A play that "); }}>Ask for another</button><button className="btn primary" onClick={onClose}>Done</button></div>}
      </div>
    </Modal>
  );
}
