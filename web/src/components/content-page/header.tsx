"use client";
// The record page's header: where the page is (stepper, status line) and what you can do (main button, ⋯ menu).
import { useEffect, useState } from "react";
import { fmtDate, nextStep, STAGES, stepAt, stepsFor } from "@/components/shell";
import { usePrWatch } from "@/lib/pr-watch";
import { act, isPublishing, isSiteKind, useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";
import { Icon } from "@/components/icons";
import { SearchCost } from "@/components/search-cost";
import type { Page } from "@/lib/types";
import { searchWorking } from "@/lib/page-review";
import { LiveLink, LivePublish, toSite } from "./publish";
import { repurposed } from "./repurpose";
import type { Tab } from "./tabs";
import { OutlineButtons } from "./reviews";
import { useMyEmail } from "@/components/first-name";
import { outlineWaits } from "@/lib/page-review";

/** Where the page is: a progress line, not tabs. Done steps get a tick, the current one is filled, the rest are muted. */
export function Stepper({ idx: given, p }: { idx: number; p?: Page }) {
  const s = useStore();
  // GitHub pages wait for the pull request to be merged between Approved and Published.
  const steps: readonly string[] = p ? stepsFor(s, p) : STAGES;
  const idx = p ? stepAt(s, p) : given;
  return (
    <ol className="cpsteps" aria-label={`Stage ${idx + 1} of ${steps.length}: ${steps[idx]}`} title={steps.join(" → ")}>
      {steps.map((x, i) => <li key={x} className={i < idx ? "done" : i === idx ? "on" : ""} aria-current={i === idx ? "step" : undefined}>
        <span className="cpdot">{i < idx ? <Icon name="check2" size={9} /> : null}</span><span className="cplabel">{x}</span>
      </li>)}
    </ol>
  );
}

/** One quiet line saying what happens next, only when it adds something the stepper doesn't. */
export function StatusLine({ p }: { p: Page }) {
  const s = useStore(); const n = nextStep(s, p, useMyEmail());
  // A spinner only while something runs: never while it waits on someone (the outline, the meaning, a teammate).
  const working = !n.you && searchWorking(s, p) && p.askProof !== "waiting";
  // Planned pages say only when they start, if there's a date.
  // a step that failed says why and stays failed (never a spinner), with Try again beside it.
  if (p.state === "queued" && p.startError && !p.go) return <div className="cpstatus small you" role="alert" style={{ color: "var(--bad)" }}>Stopped: {p.startError}.{p.research ? " The research is kept." : ""}</div>;
  const text = p.state === "queued" ? (p.go ? "Starting…" : p.startOn ? `Starts ${fmtDate(p.startOn + "T09:00:00")}` : s.mode === "auto" ? `Starts around ${fmtDate(p.due)}` : "")
    : p.state === "paused" ? "Paused. Nothing happens until you resume it." : n.text;
  if (!text) return null;
  return <div className={`cpstatus small${n.you ? " you" : ""}`}>{working && <span className="spin" />}{text}</div>;
}

export function PageActions({ p, tab, onTab }: { p: Page; tab: Tab; onTab: (t: Tab) => void }) {
  const s = useStore();
  usePrWatch(p);
  const repurposeBtn = (primary = false) => tab !== "repurpose" && <button className={`btn${primary ? " primary" : ""}`} title="LinkedIn post and carousel, a short video, a newsletter section, an ad set" onClick={() => { act.startRepurpose(p.id); onTab("repurpose"); }}>{repurposed(p) ? `Repurpose · ${repurposed(p)} sent` : "Repurpose"}</button>;
  let main: React.ReactNode = null;
  if (p.state === "queued" && p.startError && !p.go) main = <button className="btn primary" onClick={() => act.startPage(p.id)}>Try again</button>;
  else if (p.state === "proposed") main = <><button className="btn primary" onClick={() => act.approveProposed(p.id)}>Add to content plan</button><button className="btn" onClick={() => act.rejectProposed(p.id)}>Skip</button></>;
  else if (p.state === "queued") main = s.mode !== "auto" ? (p.go ? null : <button className="btn primary" title="Reads the top 10 results, what AI answers say and who they cite, then an outline for your OK before your AI writes" onClick={() => act.startPage(p.id)}>Write the brief<SearchCost /></button>) : <button className="btn primary" title="Reads the top 10 results, what AI answers say and who they cite, then an outline for your OK before your AI writes" onClick={() => act.doNext(p.id)}>Write the brief<SearchCost /></button>;
  else if (p.state === "researching" && outlineWaits(s, p)) main = <OutlineButtons p={p} />;
  else if (p.state === "paused") main = <button className="btn primary" onClick={() => act.pausePage(p.id)}>Resume</button>;
  else if (p.state === "waiting_claude") main = <button className="btn primary" onClick={() => act.connect("claude", true)}>Connect your AI</button>;
  else if (p.state === "review" && tab !== "draft") main = <button className="btn primary" onClick={() => onTab("draft")}>Review draft</button>;
  // approved with nothing sent yet (or reset when it became a new article): one button that adds it.
  else if (p.state === "approved" && !p.publish && isLive() && isSiteKind(s.connections.publish?.kind)) main = <><LivePublish p={p} />{repurposeBtn()}</>;
  else if (p.state === "approved" && p.publish?.kind === "export" && toSite(s, p)) main = <>{isPublishing(p) ? <span className="row small"><span className="spin" /> Opening the pull request…</span> : <button className="btn primary" onClick={() => act.publishToSite(p.id)}>{s.connections.publish?.kind === "github" ? "Create page and open pull request" : "Publish to Webflow"}</button>}{repurposeBtn()}</>;
  else if (p.state === "approved" && p.publish?.kind === "export") main = <><LiveLink p={p} />{isLive() && isSiteKind(s.connections.publish?.kind) && <button className="btn" onClick={() => act.publishToSite(p.id)}>Add to your site instead</button>}{repurposeBtn()}</>;
  else if (p.state === "approved" && isLive() && (p.publish?.kind === "github" || p.publish?.kind === "webflow" || p.publish?.kind === "wordpress")) main = <><LivePublish p={p} />{repurposeBtn()}</>;
  // Waiting to merge: the pull request is the one thing to do; the live check comes on its own after the merge.
  else if (p.state === "pr" && isLive()) main = <><a className="btn primary" href={p.publish?.prUrl} target="_blank" rel="noreferrer" title="Merge it on GitHub and the page goes live. We notice the merge and check it's live.">Open pull request ↗</a>{repurposeBtn()}</>;
  else if (p.state === "pr") main = <><a className={`btn ${s.connections.publish?.merger ? "" : "primary"}`} href={p.publish?.prUrl} target="_blank" rel="noreferrer">Open pull request ↗</a>{repurposeBtn()}</>;
  else if (p.state === "published") main = <><a className="btn" href={p.publish?.liveUrl} target="_blank" rel="noreferrer">View live page ↗</a>{repurposeBtn(true)}</>;
  const planned = p.state === "queued" || p.state === "paused";
  return (
    <div className="row cpactions">
      {main}
      {(planned || p.state === "pr") && <MoreMenu p={p} />}
    </div>
  );
}

/** ⋯ for a page: the start day, pause, merge into another page, remove; for a pull request, "download instead". */
export function MoreMenu({ p }: { p: Page }) {
  const s = useStore();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!(e.target as Element).closest?.(".cpmore")) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  const others = s.pages.filter((x) => x.id !== p.id && !["stopped", "proposed"].includes(x.state));
  return (
    <span className="cpmore">
      <button className="btn" aria-label="More for this page" aria-expanded={open} onClick={() => setOpen(!open)}><Icon name="dots" size={14} /></button>
      {open && <div className="cpmenu" role="menu" onClick={(e) => { if ((e.target as Element).closest?.("button, a")) setOpen(false); }}>
        {p.state === "queued" && !p.go && <label className="cpmenu-field"><span className="tiny dim">Start on a date</span><input className="input" type="date" aria-label="Start on a date" value={p.startOn ?? ""} onChange={(e) => act.startOn(p.id, e.target.value)} /></label>}
        {p.state === "queued" && <button role="menuitem" onClick={() => { act.pausePage(p.id); setOpen(false); }}><Icon name="pause" size={13} />Pause</button>}
        {(p.state === "queued" || p.state === "paused") && others.length > 0 && <label className="cpmenu-field"><span className="tiny dim">Merge into another page</span>
          <select className="input" aria-label="Merge into another page" defaultValue="" onChange={(e) => { if (e.target.value) { act.mergePages(p.id, e.target.value); setOpen(false); } }}>
            <option value="" disabled>Pick a page…</option>{others.map((x) => <option key={x.id} value={x.id}>{x.outline?.title ?? x.planTitle ?? x.keyword}</option>)}
          </select></label>}
        {p.state === "pr" && <button role="menuitem" onClick={() => { act.switchToExport(p.id); setOpen(false); }}><Icon name="file" size={13} />Can't merge it? Download instead</button>}
        {(p.state === "queued" || p.state === "paused") && <button role="menuitem" className="danger" onClick={() => { act.removePage(p.id); setOpen(false); }}><Icon name="x" size={13} />Remove from plan</button>}
      </div>}
    </span>
  );
}
