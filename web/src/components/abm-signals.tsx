"use client";
// ABM › Connections › Signals for plays: what feeds the four signal plays, one row each. Engaged reads your
// LinkedIn page and your competitors' (from Competitors); new teams read your accounts' job posts; G2 needs your own
// key; events are lists you add. A reader runs only while its play is on (Plays).
import Link from "next/link";
import { useCallback, useEffect, useState } from "react";

type Ev = { id: string; name: string; date: string; url?: string; matched: string[]; note?: string; loadAsked?: string };
type Run = { at: string; note: string };
type View = { pages: { url: string; whose: string }[]; g2: boolean; events: Ev[]; runs: Partial<Record<"engaged" | "jobs" | "g2" | "events", Run>>; on: Record<"engaged_post" | "new_team" | "g2" | "event", boolean> };

const when = (iso?: string) => (iso ? new Date(iso).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
const host = (u: string) => u.replace(/^https?:\/\/(www\.)?/, "").replace(/\/$/, "");

export function AbmSignals() {
  const [v, setV] = useState<View | null>(null); const [err, setErr] = useState(""); const [busy, setBusy] = useState("");
  const [key, setKey] = useState(""); const [ev, setEv] = useState({ name: "", date: "", url: "", pasted: "" }); const [adding, setAdding] = useState(false);
  const load = useCallback(() => fetch("/api/abm/signals", { cache: "no-store" }).then((r) => r.json()).then(setV).catch(() => setErr("Couldn't load")), []);
  useEffect(() => { void load(); }, [load]);
  const post = async (body: object, what: string) => {
    setBusy(what); setErr("");
    const r = await fetch("/api/abm/signals", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy("");
    if (!r?.ok) { setErr(j.error ?? "Couldn't save"); return false; } setV(j); return true;
  };
  if (!v) return <div className="small dim">{err || "Loading…"}</div>;
  const state = (on: boolean, run?: Run) => <span className="small dim">{on ? <span className="tag good">Play on</span> : <span className="tag mute" title="Turn its play on in Plays">Play off</span>}{run ? ` · ${when(run.at)}: ${run.note}` : on ? " · first read on the next run" : ""}</span>;
  const row = (title: string, sub: string, right: React.ReactNode, body?: React.ReactNode) => (
    <div className="tcard" style={{ padding: 14 }}>
      <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap", alignItems: "flex-start" }}>
        <div style={{ minWidth: 0 }}><b>{title}</b><div className="small dim">{sub}</div></div>{right}
      </div>
      {body && <div style={{ marginTop: 10 }}>{body}</div>}
    </div>
  );
  return (
    <div className="col" style={{ gap: 10 }}>
      {err && <div className="nudge small" role="alert">{err}</div>}
      {row("Engaged with us or a competitor", "People at your accounts who comment on or react to these LinkedIn pages' posts, read daily", state(v.on.engaged_post, v.runs.engaged),
        v.pages.length ? <div className="row small" style={{ gap: 8, flexWrap: "wrap" }}>{v.pages.map((p) => <a key={p.url} className="chip" href={p.url} target="_blank" rel="noopener">{p.whose === "you" ? "Your page" : p.whose}</a>)}<Link className="lnk small" href="/competitors">Change competitors</Link></div>
          : <div className="small dim">No LinkedIn pages yet: add your page in Company and your competitors in Competitors.</div>)}
      {row("Building a new team", "Your accounts' job posts, read weekly: a new team, a tool you replace, a high pay band, who it reports to", state(v.on.new_team, v.runs.jobs))}
      {row("G2 buyer intent", "Companies researching your category on G2, from your own G2 account (needs G2 Buyer Intent)", state(v.on.g2, v.runs.g2),
        v.g2 ? <div className="row small" style={{ gap: 8 }}><span className="tag good">Your G2 key is in</span><button className="btn ghost small" disabled={!!busy} onClick={() => post({ g2_disconnect: true }, "g2")}>Remove</button></div>
          : <div className="row" style={{ gap: 8, flexWrap: "wrap" }}><input className="input" style={{ width: 300 }} type="password" placeholder="Paste your G2 API key" value={key} onChange={(e) => setKey(e.target.value)} /><button className="btn small" disabled={!!busy || !key.trim()} onClick={async () => { if (await post({ g2_key: key }, "g2")) setKey(""); }}>{busy === "g2" ? "Checking with G2…" : "Connect G2"}</button></div>)}
      {row("Before the event", "Accounts on an event's exhibitor or speaker list: the play books meetings in the 30 days before", state(v.on.event, v.runs.events),
        <div className="col" style={{ gap: 8 }}>
          {v.events.map((e) => <div key={e.id} className="row small" style={{ gap: 10, justifyContent: "space-between", flexWrap: "wrap" }}>
            <span><b>{e.name}</b> · {when(e.date)} · {e.loadAsked ? "reading the list…" : e.note ?? `${e.matched.length} of your accounts`}{e.url ? <> · <a className="lnk" href={e.url} target="_blank" rel="noopener">{host(e.url)}</a></> : null}</span>
            <button className="btn ghost small" disabled={!!busy} onClick={() => post({ remove_event: e.id }, `rm:${e.id}`)}>Remove</button></div>)}
          {adding ? <div className="col" style={{ gap: 8, maxWidth: 560 }}>
            <div className="row" style={{ gap: 8, flexWrap: "wrap" }}><input className="input" style={{ flex: 1, minWidth: 200 }} placeholder="Event name" value={ev.name} onChange={(e) => setEv({ ...ev, name: e.target.value })} /><input className="input" type="date" value={ev.date} onChange={(e) => setEv({ ...ev, date: e.target.value })} /></div>
            <input className="input" placeholder="Exhibitor or speaker page link" value={ev.url} onChange={(e) => setEv({ ...ev, url: e.target.value })} />
            <textarea className="input" rows={3} placeholder="Or paste company names or websites, one per line" value={ev.pasted} onChange={(e) => setEv({ ...ev, pasted: e.target.value })} />
            <div className="row" style={{ gap: 8 }}><button className="btn small" disabled={!!busy} onClick={async () => { if (await post({ event: ev }, "event")) { setAdding(false); setEv({ name: "", date: "", url: "", pasted: "" }); } }}>{busy === "event" ? "Adding…" : "Add event"}</button><button className="btn ghost small" onClick={() => setAdding(false)}>Cancel</button><span className="tiny dim">Reading a link costs about $0.02</span></div>
          </div> : <button className="btn ghost small" style={{ alignSelf: "flex-start" }} onClick={() => setAdding(true)}>+ Add an event</button>}
        </div>)}
      <div className="small dim">Before any play email is written: we skip people who left the company (a job check, at most once a month a person) and anyone you're already talking to (a live reply or an open deal).</div>
    </div>
  );
}
