"use client";
// New chat: a greeting, three suggested asks, one box with a paperclip (a CSV becomes the table's rows; a text file goes
// with the first message), then the start cards. Sending opens a new table whose Assistant gets the ask first.
import { useEffect, useRef, useState } from "react";
import { useRouter } from "next/navigation";
import { post } from "./outbound-agent";
import { StartCards } from "./outbound-landing";
import { useFirstName } from "./outbound-home";
import { parseCsv } from "@/lib/csv";
import { Icon } from "./icons";

// US B2B examples; the first one follows the ideal customer when there is one.
const SUGGESTED = ["Heads of Operations at US software firms, 10–200 people", "Law firms in Texas hiring a contract manager", "Companies like my best customers, with the right person to email"];
type Attached = { name: string; kind: "csv" | "text"; rows?: Record<string, string>[]; head?: string[]; text?: string };
const MAX_TEXT = 3000;

/** Reads a CSV (rows) or a text file (its words) in the browser. */
export async function readAttachment(file: File): Promise<Attached> {
  const text = await file.text();
  if (/\.csv$/i.test(file.name) || file.type === "text/csv") {
    const all = parseCsv(text);
    const head = (all[0] ?? []).map((h) => h.trim());
    const rows = all.slice(1).filter((r) => r.some(Boolean)).map((r) => Object.fromEntries(head.map((h, i) => [h, r[i] ?? ""])));
    return { name: file.name, kind: "csv", rows, head };
  }
  return { name: file.name, kind: "text", text: text.slice(0, MAX_TEXT) };
}
/** What the Assistant reads about an attachment, under the ask. */
export const attachNote = (a: Attached) => a.kind === "csv"
  ? `(Attached ${a.name}: ${a.rows!.length.toLocaleString("en-US")} rows, columns ${a.head!.join(", ")}. They're in this table.)`
  : `(Attached ${a.name}:)\n${a.text}`;

export function NewChat() {
  // The first example follows the ideal customer: "Heads of Operations at US software companies, 10–200 people".
  const [suggested, setSuggested] = useState(SUGGESTED);
  useEffect(() => { fetch("/api/outbound/setup", { cache: "no-store" }).then((r) => r.json()).then((j) => {
    const i = j?.icp ?? {}; const t = String(i.titles?.[0] ?? ""); const ind = String(i.industries?.[0] ?? "");
    if (!t) return;
    const who = /^head of /i.test(t) ? t.replace(/^head of /i, "Heads of ") : /s$/.test(t) ? t : `${t}s`;
    const size = i.employees_min || i.employees_max ? `, ${i.employees_min ?? 1}–${i.employees_max && i.employees_max < 100000 ? i.employees_max : "any"} people` : "";
    setSuggested([`${who} at US ${ind ? `${ind.toLowerCase()} ` : ""}companies${size}`, ...SUGGESTED.slice(1)]);
  }).catch(() => {}); }, []);
  const router = useRouter(); const first = useFirstName();
  const [draft, setDraft] = useState(""); const [att, setAtt] = useState<Attached | null>(null);
  // From the Ask box on Outbound's Overview: /outbound/chat?ask=… arrives with the question and sends it (once).
  const asked = useRef(false);
  useEffect(() => { const a = new URLSearchParams(location.search).get("ask"); if (!a || asked.current) return; asked.current = true; setDraft(a); void send(a); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const [busy, setBusy] = useState(false); const [err, setErr] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  async function attach(f: File) {
    setErr(null);
    if (f.size > 5_000_000) return setErr("Up to 5 MB");
    const a = await readAttachment(f);
    if (a.kind === "csv" && !a.rows!.length) return setErr("The file has no rows");
    if (a.kind === "csv" && a.rows!.length > 5000) return setErr("Up to 5,000 rows per file");
    setAtt(a);
  }
  async function send(text: string) {
    const ask = text.trim(); if ((!ask && !att) || busy) return;
    setBusy(true); setErr(null);
    const said = [ask || "Here's my file. What can we build with it?", att && attachNote(att)].filter(Boolean).join("\n\n");
    const r = att?.kind === "csv"
      ? await post("/api/outbound/import", { name: att.name.replace(/\.csv$/i, ""), rows: att.rows })
      : await post("/api/outbound/tables", { draft: true });
    if (!r.ok) { setBusy(false); return setErr(r.j.error ?? "Couldn't open a table"); }
    router.push(`/outbound/t/${r.j.table_id}?assistant=1&ask=${encodeURIComponent(said)}`);
  }
  return (
    <div className="lp-chat">
      <h1 className="lp-hello">{first ? `Hello ${first}!` : "Hello!"}<span>What do you want to build?</span></h1>
      <div className="lp-suggest">{suggested.map((s) => <button key={s} type="button" disabled={busy} onClick={() => send(s)}><span>{s}</span><span aria-hidden>→</span></button>)}</div>
      <div className="lp-box">
        {att && <span className="lp-att"><Icon name="file" size={13} />{att.name}<span className="tiny dim">{att.kind === "csv" ? `${att.rows!.length.toLocaleString("en-US")} rows` : "text"}</span><button aria-label="Remove file" onClick={() => setAtt(null)}>✕</button></span>}
        <textarea aria-label="Describe your table" rows={4} value={draft} disabled={busy} onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter" && !e.shiftKey) { e.preventDefault(); send(draft); } }}
          placeholder="Who do you want to reach?" />
        <div className="lp-boxfoot">
          <button type="button" className="helpbtn" title="Attach a CSV or text file" aria-label="Attach a file" onClick={() => fileRef.current?.click()}><Clip /></button>
          <input ref={fileRef} type="file" hidden accept=".csv,.txt,.md,text/csv,text/plain,text/markdown" onChange={(e) => { const f = e.target.files?.[0]; if (f) attach(f); e.target.value = ""; }} />
          {err && <span className="small" style={{ color: "var(--er)" }}>{err}</span>}
          <span className="grow" />
          <button type="button" className={`lp-send ${draft.trim() || att ? "on" : ""}`} aria-label="Send" title="Send" disabled={busy || (!draft.trim() && !att)} onClick={() => send(draft)}>{busy ? <span className="pl-spin" /> : <Icon name="arrow" size={16} />}</button>
        </div>
      </div>
      <StartCards />
    </div>
  );
}

export const Clip = () => <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><path d="M21 11.5 12.5 20a5.5 5.5 0 0 1-7.8-7.8l8.5-8.5a3.7 3.7 0 0 1 5.2 5.2l-8.5 8.5a1.8 1.8 0 0 1-2.6-2.6L15 7" /></svg>;
