"use client";
// Reviews before writing: ask a teammate to approve the outline or the draft (a real email, Remind once
// an hour), the line that says who it's waiting on, and "Which GTM do you mean?" before anything is written.
import { SearchCost } from "@/components/search-cost";
import { useEffect, useState } from "react";
import { act, useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";
import { everyVisible } from "@/lib/poll";
import { ago, canRemind, needsMeaning } from "@/lib/page-review";
import { useMyEmail } from "@/components/first-name";
import { Modal } from "@/components/shell";
import type { Page } from "@/lib/types";

type Who = { email: string; name?: string };
/** The team to pick from: the server's list on live, the workspace's people in the demo. Not you. */
function useTeam(me: string): Who[] {
  const s = useStore(); const [live, setLive] = useState<Who[] | null>(null);
  useEffect(() => {
    if (!isLive()) return;
    fetch("/api/access/members", { cache: "no-store" }).then((r) => r.json()).then((j) => setLive([...(j.members ?? []).map((m: { email: string; name?: string }) => ({ email: m.email, name: m.name })),
      ...(j.invites ?? []).filter((i: { email?: string; used_at?: string }) => i.email && !i.used_at).map((i: { email: string }) => ({ email: i.email, name: "invited" }))])).catch(() => setLive([]));
  }, []);
  const all = isLive() ? live ?? [] : (s.members ?? []).filter((m) => m.state === "active" || m.state === "invited").map((m) => ({ email: m.email, name: m.name }));
  return all.filter((m) => m.email.toLowerCase() !== me && m.email !== "you");
}

/** Pick a teammate (or type an email) and send them the page to approve. */
export function AskTeammate({ p, what, onSent, onCancel }: { p: Page; what: "outline" | "draft"; onSent?: () => void; onCancel?: () => void }) {
  const me = useMyEmail(); const team = useTeam(me);
  const [pick, setPick] = useState(""); const [typed, setTyped] = useState("");
  const email = (pick === "other" || !team.length ? typed : pick).trim().toLowerCase();
  const known = team.some((m) => m.email.toLowerCase() === email && m.name !== "invited");
  const valid = /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email);
  return (
    <div className="col small" style={{ gap: 8 }}>
      {team.length > 0 && <select className="input" aria-label="Who approves it" value={pick} onChange={(e) => setPick(e.target.value)}>
        <option value="" disabled>Pick a teammate…</option>
        {team.map((m) => <option key={m.email} value={m.email}>{m.name && m.name !== "invited" ? `${m.name} · ${m.email}` : m.email}{m.name === "invited" ? " (invited)" : ""}</option>)}
        <option value="other">Someone else…</option>
      </select>}
      {(pick === "other" || !team.length) && <input className="input" type="email" aria-label="Their email" placeholder="their email" value={typed} onChange={(e) => setTyped(e.target.value)} autoFocus />}
      {valid && !known && <div className="tiny dim">Not on your team yet: the email invites them, with the right to approve Search pages.</div>}
      <div className="row" style={{ justifyContent: "flex-end" }}>
        {onCancel && <button className="btn ghost" onClick={onCancel}>Cancel</button>}
        <button className="btn primary" disabled={!valid || email === me} title={email === me ? "That's you" : undefined}
          onClick={() => { void act.askTeammate(p.id, what, email, me || undefined); onSent?.(); }}>Email them the {what}</button>
      </div>
    </div>
  );
}

/** "Waiting for ana@… to approve the outline · sent 2 min ago · Remind", or why the email didn't go out. */
export function AskStatus({ p, what, compact }: { p: Page; what: "outline" | "draft"; compact?: boolean }) {
  const me = useMyEmail(); const [, tick] = useState(0);
  useEffect(() => everyVisible(() => tick((x) => x + 1), 60_000), []);   // "sent 2 min ago" keeps counting
  const a = p.ask; if (!a || a.what !== what) return null;
  const mine = a.email === me;
  if (a.sending) return <span className="small dim row" style={{ gap: 6 }}><span className="spin" />Emailing {a.email}…</span>;
  if (a.error) return <span className={`small row${compact ? "" : " nudge"}`} style={{ gap: 6, color: "var(--er)" }}>The email to {a.email} didn&apos;t go out: {a.error}.
    <button className="linkbtn" onClick={() => void act.askTeammate(p.id, what, a.email, me || undefined)}>Try again</button>
    <button className="linkbtn" onClick={() => act.cancelAsk(p.id)}>Ask someone else</button></span>;
  const remind = canRemind(p);
  return <span className="small row" style={{ gap: 6, flexWrap: "wrap" }}>
    {mine ? <b>{a.by ? `${a.by} asked you` : "You were asked"} to approve the {what}</b> : <>Waiting for <b>{a.email}</b> to approve the {what}</>}
    <span className="dim">· sent {ago(a.sentAt)}{a.invited ? " · invited to the team" : ""}</span>
    {!mine && <><span className="dim">·</span><button className="linkbtn" disabled={!remind} title={remind ? `Email ${a.email} again` : "You can remind them once an hour"} onClick={() => void act.askTeammate(p.id, what, a.email, me || undefined)}>Remind</button>
      <span className="dim">·</span><button className="linkbtn" onClick={() => act.cancelAsk(p.id)}>Ask someone else</button></>}
  </span>;
}

/** The header's buttons while the outline waits: Approve outline, Ask a teammate. */
export function OutlineButtons({ p }: { p: Page }) {
  const me = useMyEmail(); const [open, setOpen] = useState(false);
  const asked = p.ask?.what === "outline" && !p.ask.error;
  return <>
    <button className="btn primary" onClick={() => act.approveBrief(p.id, me || undefined)}>Approve outline</button>
    {!asked && <button className="btn" onClick={() => setOpen(true)}>Ask a teammate</button>}
    {open && <Modal onClose={() => setOpen(false)}>
      <h2 style={{ margin: 0 }}>Ask a teammate to approve the outline</h2>
      <div className="small sub">They get an email with a link to this page. Nothing is written until the outline is approved.</div>
      <AskTeammate p={p} what="outline" onSent={() => setOpen(false)} onCancel={() => setOpen(false)} />
    </Modal>}
  </>;
}

/** "Which GTM do you mean?": the meanings, then the brief is made again for the one picked (or kept, if it's the one
 *  the top results already mean). */
export function MeaningAsk({ p }: { p: Page }) {
  const m = p.research?.meaning; const fit = m?.options.find((o) => o.fits)?.label ?? "";
  const [pick, setPick] = useState(fit);
  if (!m || !needsMeaning(p)) return null;
  const same = pick === m.top;
  return (
    <div className="nudge col small" style={{ gap: 8, alignItems: "flex-start" }}>
      <b>Which {m.term} do you mean?</b>
      <span className="dim">The top results for “{p.keyword}” are about {m.top}.</span>
      {m.options.map((o) => <label key={o.label} className="row" style={{ gap: 8 }}><input type="radio" name={`meaning-${p.id}`} checked={pick === o.label} onChange={() => setPick(o.label)} />
        <span>{o.label}</span><span className="tiny dim">{o.fits ? "how your site says it" : `${o.results} of the top 10`}</span></label>)}
      <div className="row" style={{ gap: 8 }}>
        <button className="btn primary" disabled={!pick} onClick={() => act.pickMeaning(p.id, pick)}>{same ? "Keep this brief" : "Rewrite the brief for this meaning"}</button>
        {!same && <SearchCost />}
      </div>
    </div>
  );
}

/** Under the status line: the meaning question, or who the outline or draft is waiting on. */
export function ReviewBar({ p }: { p: Page }) {
  if (p.state === "researching" && needsMeaning(p)) return <MeaningAsk p={p} />;
  if (p.state === "researching" && p.ask?.what === "outline") return <div><AskStatus p={p} what="outline" /></div>;
  if ((p.state === "review" || p.state === "changes") && p.ask?.what === "draft") return <div><AskStatus p={p} what="draft" /></div>;
  return null;
}
