"use client";
// Listings: getting listed where buyers and AI answers look. Reviews on G2 and Capterra against the 10-review bar,
// with one email asking happy customers; "best X" articles you're missing from and the author to pitch (the page type
// AI answers cite most); a Product Hunt checklist; an awards calendar.
import { LiveListings } from "@/components/pr-outreach";
import { Fragment, useState } from "react";
import { Meter, Fit, PrPage, SendButton } from "@/components/pr-ui";
import { PageHeader, Section, Status } from "@/components/ui";
import { ToolLogo } from "@/components/tool-logo";
import { dueLabel, pr, PH_STEPS_LABELS, REVIEW_BAR, shortDate, usePr } from "@/lib/pr";

export default function Listings() { return <PrPage title="Reviews & lists" live={<LiveListings />}><Body /></PrPage>; }

const TABS = [["reviews", "Reviews"], ["lists", "Best-of lists"], ["launches", "Launches & awards"]] as const;

function Body() {
  const p = usePr(); const l = p.listings; const [open, setOpen] = useState<string | null>(null);
  const [tab, setTab] = useState<(typeof TABS)[number][0]>("reviews");
  return (
    <div>
      <PageHeader title="Reviews & lists" sub={`${l.bestOf.filter((b) => b.state !== "listed").length} best-of lists you're missing from`} />
      <div className="tabs" role="tablist" style={{ marginBottom: 16 }}>{TABS.map(([k, label]) => <button key={k} role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{label}</button>)}</div>

      {tab === "reviews" && <Section title={<span title={`Buyers and review sites treat ${REVIEW_BAR} reviews as the bar for being taken seriously`}>Reviews</span>}>
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>Site</th><th className="num">Reviews</th><th className="num">Rating</th><th>To the {REVIEW_BAR}-review bar</th></tr></thead>
          <tbody>{l.reviews.map((r) => (
            <tr key={r.site}><td><span className="row" style={{ gap: 8 }}><ToolLogo name={r.site} size={18} /><b>{r.site}</b></span></td><td className="num">{r.count}</td><td className="num">{r.rating.toFixed(1)}</td>
              <td><span className="row" style={{ gap: 8 }}><Meter n={r.count} of={REVIEW_BAR} /><span className="small dim">{r.count >= REVIEW_BAR ? "Met" : `${REVIEW_BAR - r.count} to go`}</span></span></td></tr>
          ))}</tbody>
        </table></div>
        <div className="card col" style={{ gap: 12, marginTop: 12 }}>
          <div className="spread"><b className="small">Ask happy customers for a review</b>{l.ask.state === "sent" && <Status tone="good">Sent {shortDate(l.ask.sentAt)}</Status>}</div>
          <label className="prfield"><span>To <span>One email each, never in bulk</span></span>
            <input className="input" aria-label="Customers to ask" disabled={l.ask.state === "sent"} value={l.ask.to.join(", ")} onChange={(e) => pr.setReviewTo(e.target.value.split(",").map((x) => x.trim()).filter(Boolean))} /></label>
          {l.ask.state === "idea" ? <div className="row" style={{ justifyContent: "flex-end" }}><button className="btn primary" disabled={!l.ask.to.length} onClick={() => pr.draftReviewAsk()}>Draft review request</button></div> : <>
            <textarea className="input" rows={7} aria-label="Email" disabled={l.ask.state === "sent"} value={l.ask.text ?? ""} onChange={(e) => pr.editReviewAsk(e.target.value)} />
            {l.ask.state === "drafted" && <div className="row" style={{ justifyContent: "flex-end" }}><SendButton label={() => `Ask ${l.ask.to.length} for reviews`} disabled={!l.ask.to.length} onClick={() => pr.sendReviewAsk()} /></div>}
          </>}
        </div>
      </Section>}

      {tab === "lists" && <Section title={<span title="The 'best X' articles that rank on Google and get cited in AI answers, where your competitors are listed and you aren't">Best-of lists you&apos;re missing from</span>}>
        <div className="tcard"><table className="dt ah">
          <thead><tr><th>Article</th><th>Author</th><th className="num" title="Its position on Google for the main search">Google</th><th className="num" title="AI answers that cite this article">AI answers</th><th title="Competitors it lists and you aren't on">Lists</th><th>Status</th><th /></tr></thead>
          <tbody>{l.bestOf.map((b) => (
            <Fragment key={b.id}>
              <tr>
                <td title={`${b.title} · ${b.site}`} style={{ maxWidth: 320 }}><b>{b.title}</b> <span className="dim">· {b.site}</span></td>
                <td>{b.author}</td><td className="num">#{b.position}</td><td className="num">{b.aiCited}</td>
                <td className="dim" title={b.listed.join(", ")}>{b.listed.length} competitor{b.listed.length === 1 ? "" : "s"}</td>
                <td>{b.state === "pitched" ? <Status tone="acc">Pitched {shortDate(b.pitchedAt)}</Status> : b.state === "listed" ? <Status tone="good">Listed</Status> : b.state === "drafted" ? <Status tone="warn">Pitch ready</Status> : <Status tone="mute">Not listed</Status>}</td>
                <td>{(b.state === "idea" || b.state === "drafted") && <button className="btn small" onClick={() => { if (b.state === "idea") pr.draftAuthorPitch(b.id); setOpen(open === b.id ? null : b.id); }}>{open === b.id ? "Close" : "Pitch the author"}</button>}</td>
              </tr>
              {open === b.id && b.state === "drafted" && (
                <tr className="prsub"><td colSpan={7}>
                  <div className="col" style={{ gap: 8, padding: "4px 0" }}>
                    <span className="small dim">To {b.author} &lt;{b.email}&gt;</span>
                    <textarea className="input" rows={6} aria-label="Pitch" value={b.pitch ?? ""} onChange={(e) => pr.editAuthorPitch(b.id, e.target.value)} />
                    <div className="row" style={{ justifyContent: "flex-end" }}><SendButton small primary={false} label={(m) => `Pitch the author from ${m}`} onClick={() => { pr.pitchAuthor(b.id); setOpen(null); }} /></div>
                  </div>
                </td></tr>
              )}
            </Fragment>
          ))}</tbody>
        </table></div>
      </Section>}

      {tab === "launches" && <div>
        <Section title={<>Product Hunt <span className="dim" style={{ fontWeight: 400 }}>{l.ph.done.length} of {PH_STEPS_LABELS.length}</span></>}>
          <div className="card prcheck">{PH_STEPS_LABELS.map(([k, label]) => { const on = l.ph.done.includes(k); return (
            <label key={k} className={on ? "done" : ""}><input type="checkbox" checked={on} onChange={() => pr.togglePh(k)} /><span>{label}</span></label>); })}</div>
        </Section>
        <Section title="Awards">
          <div className="tcard"><table className="dt ah">
            <thead><tr><th>Award</th><th>Deadline</th><th>Fee</th><th className="num">Fit</th><th /></tr></thead>
            <tbody>{[...l.awards].sort((a, b) => a.deadline.localeCompare(b.deadline)).map((a) => { const closed = dueLabel(a.deadline) === "Closed"; return (
              <tr key={a.id}>
                <td title={a.category}><b>{a.name}</b> <span className="dim">· {a.category}</span></td>
                <td className={closed ? "dim" : ""}>{dueLabel(a.deadline)}</td><td className="dim">{a.fee}</td><td className="num"><Fit n={a.fit} /></td>
                <td>{a.state === "entered" ? <Status tone="good">Entered</Status> : a.state === "skipped" ? <button className="btn ghost small" onClick={() => pr.setAward(a.id, "idea")}>Skipped</button> : !closed && <span className="row" style={{ gap: 4, flexWrap: "nowrap" }}><button className="btn small" onClick={() => pr.setAward(a.id, "entered")}>Mark entered</button><button className="btn ghost small" onClick={() => pr.setAward(a.id, "skipped")}>Skip</button></span>}</td>
              </tr>); })}</tbody>
          </table></div>
        </Section>
      </div>}
    </div>
  );
}
