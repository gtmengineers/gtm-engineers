"use client";
// PR & Media's shared pieces: the page frame (demo controls, live-mode empty state), the mailbox gate on every send
// button, fit scores, and the guardrail checks shown beside a pitch.
import Link from "next/link";
import { useState, type ReactNode } from "react";
import { Shell } from "./shell";
import { LiveEmpty } from "./live-empty";
import { Skel, SkelStrip, SkelTable, Status } from "./ui";
import { Icon } from "./icons";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { mailboxOf, pr, prLoaded, usePr, type Check, type Pitch } from "@/lib/pr";
import type { StartCard } from "./agent-home";
import { PRESS_DESK_ON } from "@/lib/pr-rules";

/** The ways to start something in PR & Media (the Overview's picture cards, demo and live). */
export const PR_START: StartCard[] = [
  { href: "/pr/angles", icon: "flame", label: "Draft a pitch", line: "From a story in today's news", cta: "Draft", img: "/cards/pr-pitch.jpg" },
  { href: "/pr/journalists", icon: "users", label: "Find journalists to pitch", line: "Who wrote on your topics lately", cta: "Find", img: "/cards/pr-journalists.jpg" },
  { href: "/pr/requests", icon: "inbox", label: "Answer press requests", line: "Reporters asking for a source", cta: "Answer", img: "/cards/pr-requests.jpg" },
  { href: "/pr/podcasts", icon: "agent-pr", label: "Pitch a podcast", line: "Shows that fit, and a pitch", cta: "Find shows", img: "/cards/pr-podcast.jpg" },
  { href: "/pr/listings", icon: "list", label: "Get on best-of lists", line: "Reviews, lists and awards", cta: "Get listed", img: "/cards/pr-listings.jpg" },
].filter((c) => PRESS_DESK_ON || c.href !== "/pr/requests");   // journalist requests need the press desk (hidden for now)

/** Every PR page: the Shell with PR's demo controls. Live: the page's `live` view, else an honest "not connected yet". */
export function PrPage({ title, children, live }: { title: string; children: ReactNode; live?: ReactNode }) {
  usePr();
  if (isLive() && live) return <Shell>{live}</Shell>;
  if (isLive()) return <Shell><LiveEmpty title={title} icon="agent-pr" heading="PR & Media isn't connected yet" text="Add your topics in PR settings to start." /></Shell>;
  return <Shell demo={<PrDemo />}>{prLoaded() ? children : <div className="col" style={{ gap: 24 }}><Skel w={240} h={28} /><SkelStrip n={4} /><SkelTable rows={4} cols={4} /></div>}</Shell>;
}

function PrDemo() {
  const [open, setOpen] = useState(false); const [sure, setSure] = useState(false);
  return (
    <div className="demo gtmdemo">
      <button className="demobtn" title="Demo controls (not in the product)" onClick={() => setOpen(!open)}>Demo</button>
      {open && (
        <div className="demomenu" onMouseLeave={() => setOpen(false)}>
          <div className="label" title="Not in the product">Demo controls</div>
          <button className="btn small" onClick={() => { pr.demoReplies(); setOpen(false); }}>Opens and replies come in</button>
          <button className="btn small danger" title="Start PR & Media again" onClick={() => { if (!sure) { setSure(true); return; } pr.reset(); setOpen(false); setSure(false); }}>{sure ? "Click again to start over" : "Start PR & Media again"}</button>
        </div>
      )}
    </div>
  );
}

export const KIND_ICON = { react: "flame", data: "bars", launch: "rocket", expert: "chat" } as const;

/** The connected mailbox, or null. */
export function useMailbox() { const s = useStore(); return mailboxOf(s.connections.tools); }

/** A send button that only sends from the customer's own mailbox: with none connected it becomes "Connect Gmail".
 *  Members who can edit but not approve see it switched off. */
export function SendButton({ label, onClick, disabled, primary = true, small, title }: { label: (box: string) => string; onClick: () => void; disabled?: boolean; primary?: boolean; small?: boolean; title?: string }) {
  const box = useMailbox(); const s = useStore();
  const cls = `btn${primary ? " primary" : ""}${small ? " small" : ""}`;
  if (!box) return <Link className={cls} href="/pr/settings#mailbox" title="Pitches go out from your own mailbox">Connect Gmail</Link>;
  const may = can(s, "pr", "approve");
  return <button className={cls} disabled={disabled || !may} title={!may ? "You can edit here but not send. Ask an owner or admin." : title} onClick={onClick}>{label(box.name)}</button>;
}

/** Fit 0–100 as a dot and a number. */
export function Fit({ n }: { n: number }) {
  // A word, the score on hover.
  return <span title={`Fit ${n} of 100: how well it fits your topics, spokespeople and proof`}><Status tone={n >= 75 ? "good" : n >= 55 ? "warn" : "mute"}>{n >= 75 ? "Good" : n >= 55 ? "OK" : "Weak"}</Status></span>;
}

/** The guardrail checks for one pitch: red ones block Approve; amber ones need a yes. */
export function Checks({ checks, onYes }: { checks: Check[]; onYes?: () => void }) {
  if (!checks.length) return <div className="flag done small"><span className="row" style={{ gap: 8 }}><Icon name="check2" size={13} />Ready to approve</span></div>;
  return (
    <div className="col" style={{ gap: 4 }}>{checks.map((c) => (
      <div key={c.text} className={`flag ${c.level} small`}><span>{c.text}</span>{c.fix === "competitor" && onYes && <button className="btn small" title="Naming a competitor in a pitch needs your yes" onClick={onYes}>Yes, name it</button>}</div>
    ))}</div>
  );
}

/** A count against a bar (reviews vs the 10-review bar). */
export function Meter({ n, of }: { n: number; of: number }) {
  return <span className="prmeter" title={`${n} of ${of}`}><i style={{ width: `${Math.min(100, (n / of) * 100)}%`, background: n >= of ? "var(--ok)" : "var(--ag-pr)" }} /></span>;
}

/** A pitch campaign's state as a dot and a word. */
export function pitchStatus(x: Pitch): [string, "good" | "warn" | "acc" | "mute"] {
  if (x.state === "writing") return ["Claude is writing", "acc"];
  if (x.state === "waiting_claude") return ["Waits for your Claude", "mute"];
  if (x.state === "review") return x.msgs.some((m) => !m.skipped && m.state === "draft") ? ["Needs you", "warn"] : ["Ready to send", "acc"];
  return x.msgs.some((m) => m.state === "replied") ? ["Replied", "good"] : ["Sent", "mute"];
}
