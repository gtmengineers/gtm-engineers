"use client";
// Outbound's Review shows ABM's drafts and tasks too, from plays and 1:1 programs. The customer's
// own AI drafts it; a person edits and approves; it goes from the account owner's own mailbox. Demo reads
// lib/abm.tsx; live renders LiveAbmReview (components/abm-live.tsx) on /api/abm/plays.
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { Section, Status, Working } from "./ui";
import { Icon } from "./icons";
import { Favicon } from "./datatable";
import { SendButton } from "./abm-ui";
import { LiveAbmReview } from "./abm-live";
import { isLive } from "@/lib/mode";
import { abm, accOf, agoLabel, draftChecks, fill, personOf, ROLE_LABEL, shortDate, useAbm, words, type Draft } from "@/lib/abm";

const OPEN = ["writing", "waiting_claude", "review"];
/** How many ABM drafts and tasks wait in Review (demo; live counts on the server). */
export function useAbmReviewCount() { const p = useAbm(); return isLive() ? 0 : p.drafts.filter((d) => OPEN.includes(d.state)).length + p.tasks.filter((t) => !t.done).length; }

export function AbmReview() {
  if (isLive()) return <LiveAbmReview />;
  return <DemoReview />;
}

function DemoReview() {
  const p = useAbm(); const qs = useSearchParams();
  const drafts = p.drafts.filter((d) => OPEN.includes(d.state));
  const tasks = p.tasks.filter((t) => !t.done);
  const [open, setOpen] = useState<string | null>(qs.get("d") ?? drafts.find((d) => d.state === "review")?.id ?? null);
  if (!drafts.length && !tasks.length) return null;
  return (
    <Section title={<>ABM <span className="dim" style={{ fontWeight: 400 }}>{drafts.length + tasks.length}</span></>} action={<span className="small dim" title="Sent from each account owner's own mailbox">From your mailbox</span>}>
      <div className="lst">
        {drafts.map((d) => <DraftRow key={d.id} d={d} open={open === d.id} onToggle={() => setOpen(open === d.id ? null : d.id)} />)}
        {tasks.map((t) => { const a = accOf(p, t.accountId); const who = personOf(p, t.personId); return (
          <div key={t.id} className="lrow ob-rv">
            <Favicon domain={a?.domain ?? ""} name={a?.name} size={28} />
            <div className="ob-who"><span className="ltitle">{t.text}</span><span className="lmeta">{a && <Link href={`/outbound/accounts/${a.id}`}>{a.name}</Link>} · for {t.owner ?? a?.owner}{t.due ? ` · due ${shortDate(t.due)}` : ""}</span><span className="ob-why"><Icon name="zap" size={12} />{t.programId ? "1:1 program" : p.plays.find((x) => x.id === t.playId)?.name ?? "Task"}</span></div>
            <div className="ob-line" />
            <span className="lright">{(t.kind === "connect" || t.kind === "linkedin") && who && <a className="btn ghost small" href={`https://www.linkedin.com/search/results/people/?keywords=${encodeURIComponent(`${who.name.split(" ")[0]} ${a?.name ?? ""}`)}`} target="_blank" rel="noreferrer">Open LinkedIn</a>}<button className="btn small" onClick={() => abm.doneTask(t.id)}>Mark done</button></span>
          </div>); })}
      </div>
    </Section>
  );
}

function DraftRow({ d, open, onToggle }: { d: Draft; open: boolean; onToggle: () => void }) {
  const p = useAbm();
  const a = accOf(p, d.accountId); const who = personOf(p, d.personId);
  const why = d.programId ? `1:1 program · ${p.programs.find((x) => x.id === d.programId)?.touches.find((t) => t.id === d.touchId)?.title ?? "touch"}` : p.plays.find((x) => x.id === d.playId)?.name ?? "Your draft";
  const checks = d.state === "review" ? draftChecks(d) : [];
  return (
    <div className={`lrow ob-rv abmrv${open ? " on" : ""}`} id={`d-${d.id}`}>
      <Favicon domain={a?.domain ?? ""} name={a?.name} size={28} />
      <div className="ob-who">
        <span className="ltitle">{who?.name}</span>
        <span className="lmeta">{who?.title}{who?.role ? ` · ${ROLE_LABEL[who.role]}` : ""} · {a && <Link href={`/outbound/accounts/${a.id}`}>{a.name}</Link>}</span>
        <span className="ob-why"><Icon name="zap" size={12} />{why} · {agoLabel(d.createdAt)}</span>
      </div>
      <div className="ob-line">
        {d.state === "writing" ? <Working>Your Claude is writing it</Working>
          : d.state === "waiting_claude" ? <span className="row small" style={{ gap: 8 }}><span className="dim">Waits for your Claude</span><Link className="btn small" href="/connections#claude">Connect your AI</Link><button className="btn ghost small" onClick={() => abm.writeNow(d.id)}>Write it now</button></span>
          : open ? (
            <div className="col" style={{ gap: 6 }}>
              <input className="input" aria-label="Subject" value={d.subject} onChange={(e) => abm.editDraft(d.id, { subject: e.target.value })} />
              <textarea className="input" rows={7} aria-label="Email" value={fill(d.body)} onChange={(e) => abm.editDraft(d.id, { body: e.target.value })} />
              <span className="tiny dim">{words(fill(d.body))} words · sends as {a?.owner}</span>
              {checks.map((c) => <div key={c} className="flag red small"><span>{c}</span>{c.includes("Brain") && <Link className="btn small" href="/company/brain">Open Brain</Link>}</div>)}
            </div>
          ) : <button className="ob-linetext" title="Open the draft" onClick={onToggle}><b>{d.subject}</b> · {fill(d.body).split("\n").filter(Boolean)[1] ?? ""}</button>}
      </div>
      <span className="lright">
        {d.state === "review" && (open ? <SendButton small disabled={checks.length > 0} onSend={(box) => abm.approveSend(d.id, box)} /> : <button className="btn small" onClick={onToggle}>Review</button>)}
        {d.state === "review" && <button className="btn ghost small" title="Skip this draft" onClick={() => abm.skipDraft(d.id)}><Icon name="x" size={14} /></button>}
        {d.state !== "review" && <Status tone="mute">{d.state === "writing" ? "Writing" : "Waiting"}</Status>}
      </span>
    </div>
  );
}
