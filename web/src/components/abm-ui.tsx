"use client";
// ABM's shared pieces: the page frame (demo controls, live-mode empty state), tier, stage, score and committee
// cells, and the send button that only sends from the customer's own mailbox.
import Link from "next/link";
import { useState, type ReactNode } from "react";
import { Shell } from "./shell";
import { LiveEmpty } from "./live-empty";
import { Empty, Skel, SkelStrip, SkelTable, Status } from "./ui";
import { Spark, Delta } from "./datatable";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { can } from "@/lib/access";
import { mailboxOf } from "@/lib/pr";
import { abm, abmLoaded, abmOffline, committee, daysInStage, STAGE_LABEL, stageAt, trend, useAbm, MIN_AUDIENCE, type Account, type AbmState, type Campaign, type Stage } from "@/lib/abm";

/** Every ABM page: the Shell with ABM's demo controls. Live: an honest "not connected yet". */
export function AbmPage({ title, children }: { title: string; children: ReactNode }) {
  useAbm();
  if (isLive()) return <Shell><LiveEmpty title={title} icon="agent-abm" heading="ABM isn't connected yet" text="Target accounts, plays, pages and LinkedIn ads come next." /></Shell>;
  if (abmLoaded() && abmOffline()) return <Shell><Empty icon="info" title="Outbound is offline" text="Try again in a minute" /></Shell>;
  return <Shell demo={<AbmDemoControls />}>{abmLoaded() ? children : <div className="col" style={{ gap: 24 }}><Skel w={240} h={28} /><SkelStrip n={4} /><SkelTable rows={5} cols={6} /></div>}</Shell>;
}

export function AbmDemoControls() {
  const [open, setOpen] = useState(false); const [sure, setSure] = useState(false);
  return (
    <div className="demo gtmdemo">
      <button className="demobtn" title="Demo controls (not in the product)" onClick={() => setOpen(!open)}>Demo</button>
      {open && (
        <div className="demomenu" onMouseLeave={() => setOpen(false)}>
          <div className="label" title="Not in the product">Demo controls</div>
          <button className="btn small" onClick={() => { abm.demoSignals(); setOpen(false); }}>Signals come in</button>
          <button className="btn small" onClick={() => { abm.demoReply(); setOpen(false); }}>A reply comes in</button>
          <button className="btn small" onClick={() => { abm.demoWeek(); setOpen(false); }}>A week passes</button>
          <button className="btn small danger" title="Start ABM again" onClick={() => { if (!sure) { setSure(true); return; } abm.reset(); setOpen(false); setSure(false); }}>{sure ? "Click again to start over" : "Start ABM again"}</button>
        </div>
      )}
    </div>
  );
}

export const STAGE_TONE: Record<Stage, "good" | "warn" | "acc" | "mute"> = { unknown: "mute", aware: "acc", engaged: "warn", opportunity: "good" };

export function TierTag({ tier }: { tier?: number }) {
  if (!tier) return <span className="dim">–</span>;
  return <span className={`tag ${tier === 1 ? "acc" : "mute"}`} title={tier === 1 ? "Tier 1: per-account pages, every play" : tier === 2 ? "Tier 2: industry pages, most plays" : "Tier 3: on signals only"}>T{tier}</span>;
}

export function StageCell({ p, a, days = true }: { p: AbmState; a: Account; days?: boolean }) {
  const st = stageAt(p, a); const d = daysInStage(p, a);
  return <span title={`${STAGE_LABEL[st]} for ${d} day${d === 1 ? "" : "s"}`}><Status tone={STAGE_TONE[st]}>{STAGE_LABEL[st]}</Status>{days && <span className="dim small"> · {d >= 119 ? "120+" : d} d</span>}</span>;
}

export function ScoreCell({ p, a }: { p: AbmState; a: Account }) {
  const t = trend(p, a); const n = t.line[13]!;
  return <span className="abmscore" title={`Score ${n} of 100 · ${t.delta >= 0 ? "+" : ""}${t.delta} in 7 days · Engaged at ${p.settings.threshold}`}><b>{n}</b><Spark data={t.line} w={48} h={16} tone="var(--ag-abm)" /><Delta n={t.delta} /></span>;
}

export function CoverageCell({ p, a }: { p: AbmState; a: Account }) {
  const c = committee(p, a); const n = c.filled.length;
  return <span title={c.missing.length ? `Missing: ${c.missing.join(", ")}` : "Every role covered"} className="abmcov"><span className="abmdots">{[0, 1, 2, 3, 4].map((i) => <i key={i} className={i < n ? "on" : ""} />)}</span><span className={n < 3 ? "warnt" : ""}>{n} of 5</span></span>;
}

/** The connected mailbox, or null (the same Gmail / Outlook connection PR & Media uses). */
export function useMailbox() { const s = useStore(); return mailboxOf(s.connections.tools); }

/** Approve and send from the customer's own mailbox: with none connected it becomes "Connect Gmail". */
export function SendButton({ onSend, disabled, title, small }: { onSend: (box: string) => void; disabled?: boolean; title?: string; small?: boolean }) {
  const box = useMailbox(); const s = useStore();
  const cls = small ? "btn small" : "btn primary";
  if (!box) return <Link className={cls} href="/connections#gmail" title="Emails go out from your own mailbox">Connect Gmail</Link>;
  const may = can(s, "abm", "approve");
  return <button className={cls} disabled={disabled || !may} title={!may ? "You can edit here but not send. Ask an owner or admin." : title} onClick={() => onSend(box.name)}>Approve and send from {box.name}</button>;
}

export function Money({ n }: { n: number }) { return <>{n >= 1000 ? `$${(n / 1000).toFixed(n >= 10000 ? 0 : 1)}k` : `$${n}`}</>; }

/** A campaign's state as a dot and a word. */
export function campaignState(c: Campaign, aud: number): ["good" | "warn" | "acc" | "mute" | "bad", string] {
  if (c.state === "live") return ["good", "Live"];
  if (c.state === "paused") return ["mute", "Paused"];
  if (c.state === "approved") return ["acc", "Approved · ready to launch"];
  if (!c.companies.length || !c.titles.length || !c.creative) return ["mute", "Not set up"];
  if (aud < MIN_AUDIENCE) return ["warn", "On hold · audience too small"];
  return ["acc", "Ready to approve"];
}
