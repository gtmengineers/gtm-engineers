"use client";
// The research report, shared by Outbound's side panel and ABM's Research tab: the four sections, each fact with its
// source, the customer's yes/no questions, and the angle from their own Claude. New facts are marked.
import type { ReactNode } from "react";
import { sourceLabel, type Angle, type Fact, type Report } from "@/lib/report";

const Src = ({ url }: { url?: string }) => (url ? <a className="rr-src" href={url.startsWith("http") ? url : `https://${url}`} target="_blank" rel="noreferrer" title={url}>{sourceLabel(url)}</a> : null);
const Sec = ({ label, children }: { label: ReactNode; children: ReactNode }) => <div className="rr-sec"><span className="rr-lbl">{label}</span>{children}</div>;

export function ReportView({ r, angle, isNew = [], foot }: { r: Report; angle?: Angle | null; isNew?: string[]; foot?: ReactNode }) {
  const fresh = new Set(isNew);
  const F = ({ f }: { f: Fact }) => <p className="rr-p">{fresh.has(f.text) ? <mark>{f.text}</mark> : f.text} <Src url={f.source} /></p>;
  return (
    <div className="rr">
      {r.summary && <p className="rr-sum">{r.summary}</p>}
      <Sec label={<>The business{fresh.has("The business changed") && <span className="tag acc">changed</span>}</>}><F f={r.business} /></Sec>
      <Sec label={<>The motion{fresh.has("The motion changed") && <span className="tag acc">changed</span>}</>}><F f={r.motion} /></Sec>
      <Sec label="The signals">{r.signals.length ? <ul>{r.signals.map((s) => <li key={s.text}>{fresh.has(s.text) ? <mark>{s.text}</mark> : s.text} <Src url={s.source} /></li>)}</ul> : <p className="rr-p dim">Nothing recent found.</p>}</Sec>
      <Sec label={<>The gaps{fresh.has("The gaps changed") && <span className="tag acc">changed</span>}</>}><F f={r.gaps} /></Sec>
      {r.checks.length > 0 && <Sec label="Your questions"><ul className="rr-checks">{r.checks.map((c) => <li key={c.q}><span className={`tag ${c.answer === "yes" ? "good" : c.answer === "no" ? "" : "warn"}`}>{c.answer}</span> {c.q} <Src url={c.source} /></li>)}</ul></Sec>}
      {angle !== undefined && <Sec label="The angle · written by your Claude">
        {angle?.text ? <div className="rr-angle">{angle.text}</div> : <div className="rr-angle dim">{angle?.waiting ? "Waiting for your Claude: connect it in Settings to get the angle." : "Not written yet."}</div>}
      </Sec>}
      {foot}
      <style>{`
        .rr { display: flex; flex-direction: column; gap: 14px; }
        .rr-sum { margin: 0; font-weight: 500; }
        .rr-sec { display: flex; flex-direction: column; gap: 4px; }
        .rr-lbl { display: flex; align-items: center; gap: 6px; font-size: 11px; font-weight: 600; letter-spacing: .04em; text-transform: uppercase; color: var(--dim); }
        .rr-p { margin: 0; }
        .rr ul { margin: 0; padding-left: 16px; display: flex; flex-direction: column; gap: 4px; }
        .rr ul.rr-checks { list-style: none; padding-left: 0; }
        .rr-src { font-size: 11px; color: var(--accent); text-decoration: none; border: 1px solid var(--acc-line); border-radius: 4px; padding: 0 4px; white-space: nowrap; }
        .rr-angle { background: var(--n25); border: 1px dashed var(--border2); border-radius: 10px; padding: 10px 12px; }
        .rr mark { background: var(--hl-bg); color: inherit; border-radius: 3px; padding: 0 2px; }
      `}</style>
    </div>
  );
}
