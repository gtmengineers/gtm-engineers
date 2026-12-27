"use client";
// Inspiration: real, cited examples of great pitches, press releases, newsrooms and coverage, each with why it
// works and its source; and what journalists say they want. Static (lib/pr-inspiration.ts), the same in demo and live.
import { useSearchParams } from "next/navigation";
import { useState } from "react";
import { List, PageHeader, Row, Section } from "./ui";
import { INSPIRATION, INSPIRATION_LABEL, JOURNALIST_WANTS, type InspirationKind } from "@/lib/pr-inspiration";

const KINDS = Object.keys(INSPIRATION_LABEL) as InspirationKind[];

export function InspirationView({ title = "Inspiration" }: { title?: string }) {
  const qs = useSearchParams(); const [open, setOpen] = useState<string | null>(typeof window !== "undefined" ? window.location.hash.slice(1) || null : null);
  const [kind, setKind] = useState<InspirationKind>(KINDS.includes(qs.get("kind") as InspirationKind) ? (qs.get("kind") as InspirationKind) : "pitch");
  const rows = INSPIRATION.filter((x) => x.kind === kind);
  return (
    <div>
      <PageHeader title={title} sub="Real examples, with why they work and where they're from"
        actions={<div className="chips" role="group" aria-label="Show">{KINDS.map((k) => <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{INSPIRATION_LABEL[k]} {INSPIRATION.filter((x) => x.kind === k).length}</button>)}</div>} />
      <div className="col" style={{ gap: 8 }}>{rows.map((x) => (
        <div key={x.id} id={x.id} className="card col" style={{ gap: 6 }}>
          <div className="spread"><b><a href={x.url} target="_blank" rel="noopener noreferrer">{x.title}</a></b><button className="linkbtn small" aria-expanded={open === x.id} onClick={() => setOpen(open === x.id ? null : x.id)}>{open === x.id ? "Less" : "Why it works"}</button></div>
          <span className="small"><b>Copy this:</b> {x.takeaway}</span>
          {open === x.id && <>
            <span className="small">{x.why}</span>
            <span className="tiny dim">{x.who} · Source: <a href={x.source} target="_blank" rel="noopener noreferrer">{x.sourceName}</a></span>
          </>}
        </div>
      ))}</div>
      <Section title="What journalists want">
        <List>{JOURNALIST_WANTS.map((f) => <Row key={f.fact} title={<span className="small">{f.fact}</span>} meta={<a href={f.source} target="_blank" rel="noopener noreferrer">{f.sourceName}, {f.year}</a>} />)}</List>
      </Section>
    </div>
  );
}
