"use client";
// Manual control for a planned page: start it, pick its day, pause, send it back to ideas, remove. Used on the Board,
// the Content list and the Search overview. "Start" is a plain button; the rest live in one labeled ⋯ menu.
import { useEffect, useRef, useState } from "react";
import { Icon } from "./icons";
import { act } from "@/lib/store";
import type { Page } from "@/lib/types";
// The brief job holds and settles its own cost on the server (pipeline/search/jobs.ts); charging here too paid twice.
import { SearchCost } from "@/components/search-cost";

const day = (d: string) => new Date(d + "T00:00:00").toLocaleDateString("en-US", { weekday: "short", day: "numeric", month: "short" });

/** The controls on a planned card: start it, and a menu for its day, pause, back to ideas and remove. */
export function PlanControls({ p }: { p: Page }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  const paused = p.state === "paused";
  return (
    <span className="row plc" style={{ gap: 8 }} onClick={(e) => e.stopPropagation()}>
      {p.startOn && !p.go && !paused && <span className="tiny dim" title="Starts on this day">{day(p.startOn)}</span>}
      {paused ? <button className="btn small" onClick={() => act.pausePage(p.id)}>Resume</button>
        : !p.go && <button className="btn small" title="Start research now; Claude writes once the brief is ready" onClick={() => act.startPage(p.id)}>Write brief<SearchCost /></button>}
      <span className="plc-menu" ref={ref}>
        <button className="btn ghost small" aria-label="More for this page" aria-expanded={open} title="Start date, pause, remove" onClick={() => setOpen(!open)}><Icon name="dots" size={14} /></button>
        {open && <span className="plc-pop" role="menu">
          {!p.go && !paused && <label className="plc-date"><span className="tiny dim">Start on</span><input className="input" type="date" aria-label="Start on" value={p.startOn ?? ""} onChange={(e) => act.startOn(p.id, e.target.value)} /></label>}
          {!paused && <button role="menuitem" onClick={() => { act.pausePage(p.id); setOpen(false); }}><Icon name="pause" size={13} />Pause</button>}
          <button role="menuitem" onClick={() => { act.backToIdeas(p.id); setOpen(false); }}><Icon name="back" size={13} />Back to ideas</button>
          <button role="menuitem" className="danger" onClick={() => { act.removePage(p.id); setOpen(false); }}><Icon name="x" size={13} />Remove from plan</button>
        </span>}
      </span>
    </span>
  );
}
