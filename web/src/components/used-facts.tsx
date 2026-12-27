"use client";
// "Used N facts" under a draft: a quiet link that opens a small panel of the facts this draft's prompt leaned on, one
// line each with its section, and "Fix this", which opens the fact in Company › Knowledge with edit open. Only ids are
// stored on the draft; the text is read from the sheet now, so a fact fixed since shows its new words.
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { useLoaded, useStore } from "@/lib/store/provider";
import { sectionName } from "@/lib/brain";

export function UsedFacts({ ids, down, end }: { ids?: string[]; /** open the panel below the link */ down?: boolean; /** line the panel up with the link's right edge */ end?: boolean }) {
  const s = useStore(); const loaded = useLoaded(); const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => { if (!open) return; const f = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f); }, [open]);
  if (!ids) return null;   // not recorded (older drafts, or written where we can't see the prompt)
  if (!ids.length) return <span className="usedf none" title="This draft's prompt had no facts from Company › Knowledge">No company facts used</span>;
  const mems = s.brain?.mems ?? [];
  const rows = ids.map((id) => {
    const m = mems.find((x) => x.id === id);
    const now = m?.status === "outdated" ? mems.find((x) => x.supersedes === m.id && x.status !== "outdated") : m;
    return { id, m, now };
  });
  return (
    <span className={`usedf ${down ? "down" : ""} ${end ? "end" : ""}`} ref={box}>
      <button className="linkbtn" aria-expanded={open} title="The company facts this draft was written from" onClick={() => setOpen(!open)}>Used {ids.length} fact{ids.length === 1 ? "" : "s"}</button>
      {open && <div className="usedpop" role="dialog" aria-label="Facts this draft used">
        <div className="h">From Company › Knowledge</div>
        {!loaded ? <div className="ufr"><span className="uft dim">Reading…</span></div> : rows.map(({ id, m, now }) => (
          <div key={id} className="ufr">
            <span className="uft" title={m?.text}>{m ? m.text : <span className="dim">A fact you deleted since</span>}</span>
            <span className="ufs">{m ? (m.status === "outdated" ? "Replaced since" : sectionName(m)) : ""}</span>
            {now && <Link className="uff" href={`/company/brain?fix=${encodeURIComponent(now.id)}`}>Fix this</Link>}
          </div>
        ))}
      </div>}
    </span>
  );
}
