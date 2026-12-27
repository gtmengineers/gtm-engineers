"use client";
import { adaptivePoll } from "@/lib/poll";
// Outbound › Replies: every reply sorted by intent and age, the thread, a draft from your
// Claude, and Send (same thread, same mailbox). A clock on each open reply turns red at 5 minutes.
import { useCallback, useEffect, useState } from "react";
import { useSearchParams } from "next/navigation";
import { post } from "@/components/outbound-agent";
import { Empty, PageHeader } from "@/components/ui";
import { Icon } from "@/components/icons";

type Intent = "interested" | "more_info" | "meeting" | "wrong_person" | "price" | "not_now" | "no" | "opt_out" | "ooo" | "left" | "other";
type Mined = { id: string; status: "proposed" | "added" | "none" | "known" | "removed" | "in_review" | "in_thread"; name: string | null; email: string | null; title: string | null; why: string | null; play_id: string | null; table_id: string | null; play: string | null };
type Reply = { id: string; email: string; name: string | null; company: string | null; title: string | null; mailbox: string | null; subject: string | null; body: string | null; intent: Intent | null; reason: string | null; intent_by: string; status: "open" | "snoozed" | "closed" | "answered"; snooze_until: string | null; named_email: string | null; draft: string | null; answer: string | null; received_at: string; answered_at: string | null; mined?: Mined | null; taken?: { kind: string; label: string; href?: string } | null };
type Data = { replies: Reply[]; hot: number; intents: Record<Intent, { label: string; hot: boolean; tone: string }> };
const TABS: [string, string, (r: Reply, d: Data) => boolean][] = [
  ["open", "To answer", (r, d) => r.status === "open" && !!d.intents[r.intent ?? "other"]?.hot],
  ["snoozed", "Snoozed", (r) => r.status === "snoozed"],
  ["answered", "Answered", (r) => r.status === "answered"],
  ["closed", "Closed", (r) => r.status === "closed"],
  ["meetings", "Meetings", () => false],
];

function age(at: string, now: number) {
  const m = Math.max(0, Math.round((now - new Date(at).getTime()) / 60000));
  return m < 60 ? `${m} min` : m < 1440 ? `${Math.round(m / 60)} h` : `${Math.round(m / 1440)} d`;
}

export function Inbox() {
  const params = useSearchParams();
  const [d, setD] = useState<Data | null>(null);
  const [tab, setTab] = useState("open");
  const [at, setAt] = useState<string | null>(params.get("r"));
  const [text, setText] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ text: string; bad?: boolean } | null>(null);
  const [now, setNow] = useState(Date.now());
  const load = useCallback(async () => { const j = await fetch("/api/outbound/inbox", { cache: "no-store" }).then((r) => r.json()); setD(j); }, []);
  useEffect(() => { load(); const stopPoll = adaptivePoll(() => { setNow(Date.now()); return load(); }, { fast: 20000 }).stop; const c = setInterval(() => setNow(Date.now()), 15000); return () => { stopPoll(); clearInterval(c); }; }, [load]); // local-only: the 15 s timer only re-renders "x min ago"
  if (!d) return <div className="small dim">Loading…</div>;
  const rule = TABS.find((t) => t[0] === tab)![2];
  const list = d.replies.filter((r) => rule(r, d));
  const r = d.replies.find((x) => x.id === at) ?? list[0] ?? null;
  const draft = r ? text[r.id] ?? r.draft ?? "" : "";
  const meta = (i: Intent | null) => d.intents[i ?? "other"] ?? d.intents.other;
  async function act(body: any, done?: string) {
    if (!r) return;
    setBusy(body.action); setMsg(null);
    const { ok, j } = await post("/api/outbound/inbox", { id: r.id, ...body });
    setBusy(null);
    if (!ok) { setMsg({ text: j.error, bad: true }); return; }
    if (done) setMsg({ text: done });
    await load();
  }
  return (
    <div>
      <PageHeader title="Replies" sub={d.hot ? `${d.hot} to answer` : "Nothing waiting"} />
      <div className="chips" style={{ marginBottom: 16 }}>
        {TABS.map(([k, l, f]) => { const n = k === "meetings" ? 0 : d.replies.filter((x) => f(x, d)).length; return <button key={k} className={tab === k ? "on" : ""} onClick={() => { setTab(k); setAt(null); }}>{l}{n ? ` · ${n}` : ""}</button>; })}
      </div>
      {tab === "meetings" ? <Meetings /> : !list.length ? <Empty icon="chat" title={tab === "open" ? "No replies to answer" : "Nothing here"} text="Replies land here within a minute, sorted by what they want." /> : (
        <div className="ob-inbox">
          <div className="ob-inlist">
            {list.map((x) => {
              const m = meta(x.intent); const mins = (now - new Date(x.received_at).getTime()) / 60000;
              return (
                <button key={x.id} className={`ob-inrow ${r?.id === x.id ? "on" : ""}`} onClick={() => { setAt(x.id); setMsg(null); }}>
                  <span className="row" style={{ gap: 8, justifyContent: "space-between" }}>
                    <b className="small" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{x.name ?? x.email}</b>
                    <span className="tiny" style={{ color: x.status === "open" && m.hot && mins >= 5 ? "var(--er)" : "var(--n500)", fontWeight: x.status === "open" && m.hot && mins >= 5 ? 600 : undefined }} title={x.status === "open" && m.hot ? "Answer within 5 minutes" : undefined}><Icon name="clock" size={11} /> {age(x.received_at, now)}</span>
                  </span>
                  <span className="row tiny" style={{ gap: 6 }}><span className={`tag ${m.tone}`}>{m.label}</span><span className="dim" style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{x.company}</span></span>
                  <span className="small dim ob-inprev">{String(x.body ?? "").split("\n")[0]}</span>
                </button>
              );
            })}
          </div>
          {r && (
            <div className="card col ob-inthread" style={{ gap: 14 }}>
              <div className="spread">
                <div className="col" style={{ gap: 2 }}>
                  <b>{r.name ?? r.email}</b>
                  <span className="small dim">{[r.title, r.company, r.email].filter(Boolean).join(" · ")}</span>
                </div>
                <select className="input ob-select" aria-label="Intent" title={`${r.reason ?? ""}${r.intent_by === "person" ? " · set by you" : ""}. Change it and the next steps follow`} value={r.intent ?? "other"} onChange={(e) => act({ action: "intent", intent: e.target.value })}>
                  {(Object.keys(d.intents) as Intent[]).map((k) => <option key={k} value={k}>{d.intents[k].label}</option>)}
                </select>
              </div>
              <div className="ob-their">
                <span className="tiny dim">{r.subject} · to {r.mailbox} · {new Date(r.received_at).toLocaleString("en-US", { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" })}</span>
                <div className="ob-body small">{r.body}</div>
              </div>
              {r.mined && r.mined.status !== "none" && r.mined.status !== "removed" && (
                <div className="ob-mined small" title={r.mined.why ?? undefined}>
                  <Icon name="user" size={14} />
                  <span className="grow">New contact from this reply: <b>{r.mined.name ?? r.mined.email}</b>{r.mined.title ? `, ${r.mined.title}` : ""}{r.mined.email && r.mined.name ? ` · ${r.mined.email}` : ""}
                    <span className="dim">{r.mined.status === "proposed" ? ` · in Review${r.mined.play ? ` for ${r.mined.play}` : ""}` : r.mined.status === "known" ? " · already known" : r.mined.status === "in_review" || r.mined.status === "in_thread" ? " · " : " · saved to People"}</span>
                    {r.mined.status === "in_review" && <a href="/outbound/review" title="One message per person: their draft waits in Review">Already drafted in Review</a>}
                    {r.mined.status === "in_thread" && <span className="dim" title="One message per person: they're in a reply thread from the last 7 days">Already in this thread</span>}</span>
                  {r.mined.status === "proposed" && <><a className="btn small" href={r.mined.play_id ? "/outbound/review" : `/outbound/t/${r.mined.table_id}`}>Review</a>
                    <button className="btn ghost small" disabled={!!busy} title="Take their draft out of Review" onClick={() => act({ action: "remove_contact", contact_id: r.mined!.id }, "Removed")}>Undo</button></>}
                </div>
              )}
              {r.mined?.status === "none" && <span className="tiny dim">No new contact named in this reply.</span>}
              {r.status === "answered" ? (
                <div className="col" style={{ gap: 4 }}><span className="tiny dim">Your answer · {r.answered_at ? age(r.answered_at, now) + " ago" : ""}</span><div className="ob-body small">{r.answer}</div></div>
              ) : r.intent === "opt_out" || r.intent === "no" ? (
                <span className="small dim">Closed. Added to Never contact and blocked in your sending tool.</span>
              ) : r.intent === "left" ? (
                <span className="small dim">Left the company. Closed.</span>
              ) : r.intent === "ooo" ? (
                <span className="small dim">Out of office. Counted as reached; the follow-up still goes.</span>
              ) : (
                <>
                  {r.intent === "wrong_person" && (
                    <label className="row small" style={{ gap: 8 }} title="A new email goes to the person they named, with them cc'd">
                      <span className="nowrap">To</span>
                      <input className="input grow" aria-label="Named person's email" placeholder="name@company.com" defaultValue={r.named_email ?? ""} onBlur={(e) => e.target.value.trim() && e.target.value.trim() !== r.named_email && act({ action: "named", email: e.target.value.trim() })} />
                      <span className="dim nowrap">cc {r.email}</span>
                    </label>
                  )}
                  {r.status === "snoozed" && <span className="small dim">Snoozed until {r.snooze_until}. It comes back to To answer then.</span>}
                  {r.taken ? (
                    <span className="small" title={r.taken.kind === "review" ? "One message per person. Skip their draft in Review to write to them here instead" : "One message per person, within 7 days"}>
                      <Icon name="check2" size={14} /> {r.taken.href ? <a href={r.taken.href}>{r.taken.label}</a> : r.taken.label}
                    </span>
                  ) : <textarea className="input" aria-label="Reply" rows={6} value={draft} placeholder="Your reply" onChange={(e) => setText({ ...text, [r.id]: e.target.value })} />}
                  <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
                    {msg && <span className={`small ${msg.bad ? "bad" : "dim"}`} style={{ marginRight: "auto" }}>{msg.text}</span>}
                    <button className="btn ghost small" disabled={!!busy} title="Back in 90 days" onClick={() => act({ action: "snooze", until: new Date(Date.now() + 90 * 86_400_000).toISOString().slice(0, 10) }, "Snoozed")}>Snooze</button>
                    <button className="btn ghost small" disabled={!!busy} onClick={() => act({ action: "snooze", until: null }, "Closed")}>Close</button>
                    <button className="btn primary" disabled={!!busy || !draft.trim() || !!r.taken} title={`Sent from ${r.mailbox} in the same thread`} onClick={() => act({ action: "send", text: draft }, "Sent")}>{busy === "send" ? "Sending…" : "Send reply"}</button>
                  </div>
                </>
              )}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

type Booking = { id: string; source: string; email: string; name: string | null; starts_at: string; status: string; reminders: { kind: string; due_at: string; status: string }[] };
const WHEN = (d: string) => new Date(d).toLocaleString("en-US", { weekday: "short", day: "numeric", month: "short", hour: "numeric", minute: "2-digit" });

/** Booked meetings: reminders, showed / no-show, and adding one by hand until a calendar is connected. */
function Meetings() {
  const [d, setD] = useState<{ bookings: Booking[]; show_rate: { rate: number | null; showed: number; no_show: number }; hook: string } | null>(null);
  const [n, setN] = useState({ email: "", name: "", starts_at: "" });
  const [err, setErr] = useState<string | null>(null);
  const load = useCallback(async () => setD(await fetch("/api/outbound/bookings", { cache: "no-store" }).then((r) => r.json())), []);
  useEffect(() => { load(); }, [load]);
  if (!d) return <div className="small dim">Loading…</div>;
  const act = async (body: any) => { const { ok, j } = await post("/api/outbound/bookings", body); setErr(ok ? null : j.error); load(); };
  const sr = d.show_rate;
  return (
    <div className="col" style={{ gap: 16 }}>
      <div className="spread">
        <span className="small">{sr.rate === null ? <span className="dim">Show rate appears once meetings are marked</span> : <>Show rate <b>{Math.round(sr.rate * 100)}%</b> <span className="dim">· {sr.showed} showed, {sr.no_show} didn't · aim for 70–80%</span></>}</span>
        <button className="btn ghost small" title={`Calendly or Cal.com: add this webhook URL for bookings and cancels. ${d.hook}`} onClick={() => navigator.clipboard?.writeText(d.hook)}>Copy calendar webhook</button>
      </div>
      <div className="card row" style={{ gap: 8, flexWrap: "wrap" }}>
        <input className="input" style={{ width: 240 }} aria-label="Email" placeholder="name@company.com" value={n.email} onChange={(e) => setN({ ...n, email: e.target.value })} />
        <input className="input" style={{ width: 180 }} aria-label="Name" placeholder="Full name" value={n.name} onChange={(e) => setN({ ...n, name: e.target.value })} />
        <input className="input" style={{ width: 220 }} aria-label="When" type="datetime-local" value={n.starts_at} onChange={(e) => setN({ ...n, starts_at: e.target.value })} />
        <button className="btn" disabled={!n.email || !n.starts_at} title="Confirmation now, then reminders at 24 h, 4 h, 1 h and 10 min, in their reply thread" onClick={async () => { await act({ action: "add", email: n.email, name: n.name || null, starts_at: new Date(n.starts_at).toISOString() }); setN({ email: "", name: "", starts_at: "" }); }}>Add meeting</button>
        {err && <span className="small bad">{err}</span>}
      </div>
      {!d.bookings.length ? <Empty icon="calendar" title="No meetings yet" text="Bookings from your calendar land here, with their reminders." /> : (
        <div className="tcard"><table className="dt">
          <thead><tr><th>Who</th><th>When</th><th title="Confirmation, 24 h, 4 h, 1 h, 10 min">Reminders</th><th>Status</th><th /></tr></thead>
          <tbody>{d.bookings.map((b) => { const past = new Date(b.starts_at).getTime() < Date.now(); return (
            <tr key={b.id}>
              <td><b className="small">{b.name ?? b.email}</b>{b.name && <div className="tiny dim">{b.email}</div>}</td>
              <td className="small">{WHEN(b.starts_at)}</td>
              <td className="row tiny" style={{ gap: 4, flexWrap: "wrap" }}>{b.reminders.map((m) => <span key={m.kind} className={`tag ${m.status === "sent" ? "good" : m.status === "due" ? "mute" : "warn"}`} title={`${m.status} · ${WHEN(m.due_at)}`}>{m.kind === "confirm" ? "Confirm" : m.kind}</span>)}</td>
              <td><span className={`tag ${b.status === "showed" ? "good" : b.status === "no_show" || b.status === "cancelled" ? "bad" : "acc"}`}>{{ booked: "Booked", showed: "Showed", no_show: "No-show", cancelled: "Canceled" }[b.status] ?? b.status}</span></td>
              <td style={{ textAlign: "right" }} className="nowrap">
                {b.status === "booked" && !past && <button className="btn ghost small" onClick={() => act({ action: "cancel", id: b.id })}>Cancel</button>}
                {b.status !== "cancelled" && past && <><button className="btn ghost small" onClick={() => act({ action: "show", id: b.id, showed: true })}>Showed</button><button className="btn ghost small" onClick={() => act({ action: "show", id: b.id, showed: false })}>No-show</button></>}
              </td>
            </tr>); })}</tbody>
        </table></div>
      )}
    </div>
  );
}
