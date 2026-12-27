"use client";
// An outreach email Claude drafted from the Brand Kit: edit, copy, send it yourself, mark it sent. We never send in your name.
import { useState } from "react";
import { act, useStore } from "@/lib/store";
import { Modal } from "./shell";
import { UsedFacts } from "./used-facts";

export function OutreachModal({ domain, onClose }: { domain: string; onClose: () => void }) {
  const s = useStore(); const o = s.outreach?.find((x) => x.domain === domain);
  const [copied, setCopied] = useState(false);
  if (!o) return null;
  // Live: written by your AI as a job; while it writes, say so; if it failed, offer to try again.
  if (o.state === "writing" || (o.error && !o.body)) return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Outreach to {domain}</h2>
      {o.state === "writing" ? <div className="small sub">Your AI is writing this from your company profile. It shows here when it's ready; you can close this.</div>
        : <><div className="small" style={{ color: "var(--er)" }}>{o.error}</div><div className="row"><button className="btn primary" onClick={() => act.draftOutreach(domain, o.brand ?? "")}>Try again</button></div></>}
    </Modal>
  );
  return (
    <Modal onClose={onClose}>
      <h2 style={{ margin: 0 }}>Outreach to {domain}</h2>
      <div className="small sub">Claude wrote this from your Brand Kit. Edit it, copy it into your email, send it yourself, then mark it sent. We never send in your name.</div>
      <div className="small"><b>Subject:</b> {o.subject}</div>
      <textarea aria-label="Message" className="input" rows={10} value={o.body} onChange={(e) => act.editOutreach(domain, e.target.value)} />
      <div className="row">
        <UsedFacts ids={o.facts} /><span className="grow" />
        <button className="btn" onClick={() => { navigator.clipboard?.writeText(`${o.subject}\n\n${o.body}`); setCopied(true); }}>{copied ? "Copied ✓" : "Copy email"}</button>
        {o.state === "sent" ? <span className="tag good">Sent {o.at}</span> : <button className="btn primary" onClick={() => { act.markOutreachSent(domain); onClose(); }}>Mark as sent</button>}
      </div>
    </Modal>
  );
}
