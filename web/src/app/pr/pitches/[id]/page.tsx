"use client";
// One pitch: who it goes to on the left, the email in the middle (a personal opening per journalist, then the shared
// body, then the opt-out line), notes on the right. Approve each journalist's pitch on its own (no approve-all), then
// send the approved ones from Gmail or Outlook, up to the daily limit.
// After sending: opens and replies per journalist, and one follow-up when it's due.
import { LivePitchRoute } from "@/components/pr-outreach";
import Link from "next/link";
import { useParams, useRouter, useSearchParams } from "next/navigation";
import { Suspense } from "react";
import { ClaudeGate } from "@/components/gtm-ui";
import { Icon } from "@/components/icons";
import { Checks, pitchStatus, PrPage, SendButton, useMailbox } from "@/components/pr-ui";
import { Empty, PageHeader, Section, Status, Working } from "@/components/ui";
import { useStore } from "@/lib/store";
import {
  addWorkingDays, agoLabel, bodyText, followUpDue, proofLine, jOf, KIND_LABEL, MAX_WORDS, msgChecks, OPT_OUT, pr, shortDate, tiedArticle, usePr, words, type PitchMsg,
} from "@/lib/pr";

export default function PitchPage() { return <PrPage title="Pitch" live={<Suspense><LivePitchRoute /></Suspense>}><Suspense><Body /></Suspense></PrPage>; }

const MSG: Record<string, [string, "good" | "warn" | "acc" | "mute"]> = { draft: ["To approve", "warn"], approved: ["Approved", "acc"], queued: ["Goes tomorrow", "acc"], sent: ["Sent", "mute"], opened: ["Opened", "acc"], replied: ["Replied", "good"] };

function Body() {
  const p = usePr(); const s = useStore(); const box = useMailbox(); const router = useRouter();
  const { id } = useParams<{ id: string }>(); const qs = useSearchParams();
  const x = p.pitches.find((y) => y.id === id);
  if (!x) return <Empty icon="send" title="Pitch not found" action={<Link className="btn" href="/pr/pitches">Pitches</Link>} />;
  const to = x.msgs.filter((m) => !m.skipped); const skipped = x.msgs.filter((m) => m.skipped);
  const sel = x.msgs.find((m) => m.jid === qs.get("j")) ?? to.find((m) => m.state === "draft") ?? to[0] ?? x.msgs[0];
  const pick = (jid: string) => router.replace(`/pr/pitches/${x.id}?j=${jid}`);
  const approved = to.filter((m) => m.state === "approved" || m.state === "queued").length;
  const st = pitchStatus(x); const list = p.lists.find((l) => l.id === x.listId);
  const editable = x.state === "review";
  const checksOf = (m: PitchMsg) => msgChecks(x, m, jOf(p, m.jid)!, s.proof);
  return (
    <div>
      <PageHeader back={["/pr/pitches", "Pitches"]} title={x.title}
        sub={`${KIND_LABEL[x.kind]} · ${to.length} journalist${to.length === 1 ? "" : "s"}${list ? ` · ${list.name}` : ""}${box ? ` · from ${box.as}` : ""}`}
        actions={<><Status tone={st[1]}>{st[0]}</Status>{x.state === "review" && <SendButton primary={approved > 0} label={(b) => `Send ${approved || ""} from ${b}`.replace("  ", " ")} disabled={!approved} title="Only approved pitches go, up to your daily limit" onClick={() => pr.send(x.id)} />}</>} />
      {x.state === "waiting_claude" && <><ClaudeGate what="Pitches are" />{s.connections.claude && <button className="btn small" style={{ marginTop: 8 }} onClick={() => pr.writeNow(x.id)}>Write pitches</button>}</>}
      {x.state === "writing" && <Working>Your Claude is writing a personal opening for {to.length === 1 ? "1 journalist" : `each of ${to.length} journalists`}, from their latest article</Working>}

      {(x.state === "review" || x.state === "sent") && sel && (
        <>
          {editable ? <div className="row" style={{ gap: 12, margin: "4px 0 16px" }}>
            <div className="chips" role="group" aria-label="Exclusive or embargo" title="Exclusive: one journalist gets it first. Embargo: nobody publishes before the date.">
              {(["none", "exclusive", "embargo"] as const).map((k) => <button key={k} disabled={!editable} className={x.exclusive === k ? "on" : ""} onClick={() => pr.editPitch(x.id, { exclusive: k })}>{k === "none" ? "Standard" : k === "exclusive" ? "Exclusive" : "Embargo"}</button>)}
            </div>
            {x.exclusive === "embargo" && <label className="row small" style={{ gap: 6 }}>Until <input className="input" type="date" style={{ width: "auto", padding: "4px 8px" }} disabled={!editable} value={x.embargo ?? ""} onChange={(e) => pr.editPitch(x.id, { embargo: e.target.value })} /></label>}
            {x.exclusive === "exclusive" && to.length > 1 && <span className="small" style={{ color: "var(--wn)" }}>An exclusive goes to one journalist · {to.length} picked</span>}
          </div> : <div style={{ height: 8 }} />}
          <div className="prgrid">
            <nav className="prwho" aria-label="Journalists">
              {to.map((m) => { const j = jOf(p, m.jid)!; const c = m.state === "draft" ? checksOf(m) : []; return (
                <button key={m.jid} className={sel.jid === m.jid ? "on" : ""} onClick={() => pick(m.jid)}>
                  <b className="small">{j.name}</b><span className="lmeta">{j.outlet}</span>
                  <span className="row" style={{ gap: 6 }}><Status tone={MSG[m.state]![1]}>{MSG[m.state]![0]}</Status>{c.some((k) => k.level === "red") && <span className="tiny" style={{ color: "var(--er)" }}>{c.length} to fix</span>}{m.followUp?.state === "sent" && <span className="tiny dim">Followed up</span>}{followUpDue(p, m) && <span className="tiny" style={{ color: "var(--wn)" }}>Follow-up due</span>}</span>
                </button>); })}
              {skipped.map((m) => { const j = jOf(p, m.jid); return (
                <button key={m.jid} className={`off${sel.jid === m.jid ? " on" : ""}`} onClick={() => pick(m.jid)} title={m.skipped}>
                  <span className="small">{j?.name}</span><span className="lmeta">Left out · {m.skipped!.split(" · ")[0]}</span>
                </button>); })}
            </nav>
            {editor(sel)}
            {notes(sel.jid, x.listId)}
          </div>
        </>
      )}

      {x.log.length > 0 && <Section title="History"><div className="col" style={{ gap: 4 }}>{x.log.slice(0, 8).map((l, i) => <span key={i} className="small"><span className="dim">{shortDate(l.at)}</span> · {l.text}</span>)}</div></Section>}
    </div>
  );

  // Plain functions, not components: defined inside Body, a component would remount (and lose focus) on every keystroke.
  function editor(m: PitchMsg) {
    const j = jOf(p, m.jid)!; const body = bodyText(x!, s.proof); const checks = checksOf(m);
    const n = words(`${m.opening} ${body}`); const tie = tiedArticle(j, m.opening);
    const draft = m.state === "draft" && editable && !m.skipped;
    if (m.skipped) return <div className="card"><Empty icon="info" title={`Not pitched: ${j.name}`} text={m.skipped} /></div>;
    return (
      <div className="card preditor">
        <div className="small"><span className="dim">To</span> {j.name} &lt;{j.email}&gt;</div>
        <label className="prfield"><span>Subject <span>Same for everyone</span></span><input className="input" disabled={!editable} value={x!.subject} onChange={(e) => pr.editPitch(x!.id, { subject: e.target.value })} /></label>
        <label className="prfield"><span>Personal line <span title={tie ? `Ties to "${tie.title}"` : "Mention their latest article"}>{tie ? `Ties to “${tie.title.slice(0, 40)}${tie.title.length > 40 ? "…" : ""}”` : "Mention their recent article"}</span></span>
          <textarea className="input propen" rows={2} disabled={!draft} value={m.opening} onChange={(e) => pr.editOpening(x!.id, m.jid, e.target.value)} /></label>
        <label className="prfield"><span>Pitch <span>Same for everyone · {"{proof}"} is a customer result from your Brain</span></span>
          <textarea className="input" rows={8} disabled={!editable} title={editable ? `{proof} becomes: ${proofLine(s.proof)}` : undefined} value={editable ? x!.body : body} onChange={(e) => pr.editPitch(x!.id, { body: e.target.value })} /></label>
        <div className="prfoot"><Icon name="info" size={12} /><span title="In every email, can't be removed">{OPT_OUT}</span></div>
        <div className="spread small"><span className={n > MAX_WORDS ? "bad" : "dim"} title="Most journalists want pitches under 200 words">{n} / {MAX_WORDS} words</span>{x!.exclusive !== "none" && <span className="dim">{x!.exclusive === "embargo" ? `Embargoed until ${x!.embargo}` : "Offered as an exclusive"}</span>}</div>
        {draft && <Checks checks={checks} onYes={() => pr.editPitch(x!.id, { competitorOk: true })} />}
        {editable && !m.skipped && (
          <div className="row" style={{ justifyContent: "flex-end" }}>
            <button className="btn ghost small" title="Leave this journalist out of this pitch" onClick={() => pr.drop(x!.id, m.jid)}>Leave out</button>
            {m.state === "draft"
              ? <button className={`btn${approved ? "" : " primary"}`} disabled={checks.length > 0} title={checks.length ? "Fix the checks first" : undefined} onClick={() => { pr.approve(x!.id, m.jid); const next = to.find((y) => y.jid !== m.jid && y.state === "draft"); if (next) pick(next.jid); }}>Approve pitch to {j.name.split(" ")[0]}</button>
              : <button className="btn small" onClick={() => pr.unapprove(x!.id, m.jid)}>Back to draft</button>}
          </div>
        )}
        {m.sentAt && results(m)}
      </div>
    );
  }

  function results(m: PitchMsg) {
    const j = jOf(p, m.jid)!; const due = followUpDue(p, m); const from = addWorkingDays(m.sentAt!, p.settings.followUpDays);
    return (
      <div className="col" style={{ gap: 8, borderTop: "1px solid var(--line)", paddingTop: 12 }}>
        <div className="row small" style={{ gap: 16 }}>
          <span><span className="dim">Sent</span> {shortDate(m.sentAt)}</span>
          <span><span className="dim">Opened</span> {m.openedAt ? agoLabel(m.openedAt) : "Not yet"}</span>
          <span><span className="dim">Replied</span> {m.repliedAt ? agoLabel(m.repliedAt) : "Not yet"}</span>
        </div>
        {m.reply && <div className="prquote">{m.reply}</div>}
        {m.state === "replied" && !m.handled && <div className="row" style={{ justifyContent: "flex-end" }}><a className="btn small" href={`mailto:${j.email}?subject=${encodeURIComponent(`Re: ${x!.subject}`)}`}>Reply in {box?.name ?? "your mail"}</a><button className="btn small" onClick={() => pr.markHandled(x!.id, m.jid)}>Mark as replied</button></div>}
        {m.followUp?.state === "sent" && <span className="small dim">Followed up {shortDate(m.followUp.at)} · that&apos;s the only follow-up</span>}
        {!m.followUp && m.state !== "replied" && !due && <span className="small dim" title={`One follow-up, ${p.settings.followUpDays} working days after sending, only if they haven't replied`}>Follow-up possible from {shortDate(from.toISOString())}</span>}
        {due && <div className="row"><span className="small grow">No reply in {p.settings.followUpDays} working days</span><button className="btn small" onClick={() => pr.draftFollowUp(x!.id, m.jid)}>Draft follow-up</button></div>}
        {m.followUp?.state === "draft" && <>
          <textarea className="input" rows={3} aria-label="Follow-up" value={m.followUp.text} onChange={(e) => pr.editFollowUp(x!.id, m.jid, e.target.value)} />
          <div className="prfoot"><Icon name="info" size={12} />{OPT_OUT}</div>
          <div className="row" style={{ justifyContent: "flex-end" }}><SendButton small label={(b) => `Send follow-up from ${b}`} onClick={() => pr.sendFollowUp(x!.id, m.jid)} /></div>
        </>}
      </div>
    );
  }

  function notes(jid: string, listId?: string) {
    const j = jOf(p, jid); const l = p.lists.find((y) => y.id === listId);
    if (!j) return null;
    return (
      <aside className="prnotes">
        <div className="card"><h3>Notes on {j.name.split(" ")[0]}</h3><textarea className="input" rows={3} aria-label="Notes" placeholder="What they like, what to avoid" value={j.notes} onChange={(e) => pr.setNote(j.id, e.target.value)} /></div>
        {l?.notes && <div className="card"><h3>{l.name}</h3><span className="small">{l.notes}</span></div>}
        <div className="card"><h3>Latest from {j.outlet}</h3><div className="col" style={{ gap: 6 }}>{j.articles.map((a) => <a key={a.url} className="small" href={a.url} target="_blank" rel="noopener noreferrer">{a.title} <span className="dim">· {agoLabel(a.date)}</span></a>)}</div></div>
        <div className="card small"><span className="dim">Replies to {j.replyRate}% of pitches · </span><Link href={`/pr/journalists/${j.id}`}>Profile</Link></div>
      </aside>
    );
  }
}
