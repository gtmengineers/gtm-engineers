"use client";
// "Upload plan": a content plan made outside, in any format, into the plan. Step 1 bring it in (a file, a
// link, or pasted text). Step 2 the preview: every row with its type, where it came from, what it needs, duplicates and
// pages it would compete with; fix or untick, then one button adds them.
import { useMemo, useRef, useState } from "react";
import { act, useStore } from "@/lib/store";
import { checkRow, NOT_WRITTEN, TYPE_GOES, TYPE_LABEL, type ImportRow, type ImportType } from "@/lib/plan-import";
import { Modal } from "./shell";
import { gtm } from "@/lib/gtm";

const TYPES = Object.keys(TYPE_LABEL) as ImportType[];
const ACCEPT = ".csv,.tsv,.txt,.md,.xlsx,.xlsm,.docx,.pptx,.pdf,.png,.jpg,.jpeg,.webp";
const TEMPLATE = "Type,Keyword,Title,Page to improve,Publish date,Outline,Notes\nBlog post,contract renewal reminders,How to never miss a contract renewal,,2026-12-08,What a renewal reminder is; Setting 90/60/30 day alerts; Who owns renewals,For legal ops leads\nCompare page,ironclad alternatives,The best Ironclad alternatives,,2026-12-15,,Be fair; include pricing\nCase study,,How Acme cut review time by 40%,,2026-12-22,,Call notes: 40% faster reviews; 3 lawyers; quote from Jane (GC)\nFeature page,contract approval workflow,,/features/approvals,,,\nWhite paper,,State of contract operations 2027,,2027-01-12,,Survey of 120 legal teams\nWebinar,,Live demo: renewals in 10 minutes,,2027-01-20,,\n";

export function PlanImportButton({ primary = false, onAdded }: { primary?: boolean; /** How many were added (the chat says so). */ onAdded?: (n: number) => void }) {
  const [open, setOpen] = useState(false);
  return <>
    <button className={`btn ${primary ? "primary" : ""}`} onClick={() => setOpen(true)} title="A content plan from a sheet, PDF, Word, Google link or pasted text">Upload plan</button>
    {open && <PlanImport onClose={() => setOpen(false)} onAdded={onAdded} />}
  </>;
}

type Row = ImportRow & { on: boolean };
export function PlanImport({ onClose, onAdded }: { onClose: () => void; onAdded?: (n: number) => void }) {
  const s = useStore();
  const [rows, setRows] = useState<Row[] | null>(null);
  const [via, setVia] = useState<{ via: string; label: string } | null>(null);
  const [busy, setBusy] = useState(""); const [err, setErr] = useState("");
  const [link, setLink] = useState(""); const [text, setText] = useState(""); const [drag, setDrag] = useState(false);
  const file = useRef<HTMLInputElement>(null);

  const read = async (body: FormData | { link?: string; text?: string }, what: string) => {
    setErr(""); setBusy(what);
    try {
      const r = await fetch("/api/search/plan-import", body instanceof FormData ? { method: "POST", body } : { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) { setErr(j.error ?? "That didn't work. Try again."); return; }
      const all: ImportRow[] = j.rows ?? [];
      setRows(all.map((x) => ({ ...x, on: !checkRow(x, s, all).dup })));
      setVia({ via: j.via, label: j.label });
    } catch { setErr("That didn't work. Try again."); } finally { setBusy(""); }
  };
  const upload = (files: FileList | null) => { if (!files?.length) return; const f = new FormData(); [...files].slice(0, 10).forEach((x) => f.append("file", x)); void read(f, files.length > 1 ? `${files.length} files` : files[0]!.name); };
  const set = (i: number, patch: Partial<Row>) => setRows((rs) => rs!.map((r, n) => (n === i ? { ...r, ...patch, ...(patch.keyword !== undefined ? { keywordGuessed: false } : {}) } : r)));
  const checks = useMemo(() => (rows ?? []).map((r) => checkRow(r, s, rows ?? [])), [rows, s]);
  const picked = (rows ?? []).filter((r) => r.on && r.keyword.trim());
  // LinkedIn posts go to the Social agent's Posts, newsletter items to the next issue's plan; the rest to
  // Search's plan (team items stay on its calendar).
  const add = () => {
    const rows = picked.map(({ on: _on, ...r }) => r);
    const item = (r: ImportRow) => ({ title: r.title || r.keyword, date: r.date || null, notes: [r.outline.join("; "), r.notes].filter(Boolean).join("\n") || null, source: r.source || null });
    const sent = gtm.fromPlan(rows.filter((r) => r.type === "social").map(item)) + gtm.nlFromPlan(rows.filter((r) => r.type === "newsletter").map(item));
    const n = sent + act.importPlan(rows.filter((r) => r.type !== "social" && r.type !== "newsletter"), sent);
    if (n) { onAdded?.(n); onClose(); } else setErr("Nothing new to add: those are already in your plan.");
  };
  const download = () => { const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([TEMPLATE], { type: "text/csv" })); a.download = "content-plan-template.csv"; a.click(); };

  // Grouped by type, in the plan's order within each.
  const groups = TYPES.map((t) => ({ t, items: (rows ?? []).map((r, i) => ({ r, i })).filter((x) => x.r.type === t) })).filter((g) => g.items.length);

  return (
    <Modal onClose={onClose} wide>
      <div className="pim">
        <div className="col" style={{ gap: 2 }}>
          <h2 style={{ margin: 0 }}>Upload plan</h2>
          <span className="small dim">{rows ? `${rows.length} found in ${via?.label}${via?.via === "ai" ? " · read by your AI" : ""}` : "Blogs, compare pages, case studies, white papers, posts, webinars: anything in your plan"}</span>
        </div>

        {!rows && <>
          <div className={`pim-drop ${drag ? "on" : ""}`} onDragOver={(e) => { e.preventDefault(); setDrag(true); }} onDragLeave={() => setDrag(false)} onDrop={(e) => { e.preventDefault(); setDrag(false); upload(e.dataTransfer.files); }}>
            <b>Drop your plan here</b>
            <span className="small dim">Sheet, Excel, CSV, PDF, Word, PowerPoint or a picture</span>
            <button className="btn primary" disabled={!!busy} onClick={() => file.current?.click()}>Choose file</button>
            <input ref={file} type="file" hidden multiple accept={ACCEPT} onChange={(e) => upload(e.target.files)} />
          </div>
          <label className="col small" style={{ gap: 4 }}><b>Or paste a link</b>
            <span className="row" style={{ gap: 8 }}><input className="input grow" aria-label="Link to your plan" placeholder="Google Sheet, Doc or Slides (shared with anyone with the link), Notion…" value={link} onChange={(e) => setLink(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && link.trim()) void read({ link }, "the link"); }} />
              <button className="btn" disabled={!link.trim() || !!busy} onClick={() => read({ link }, "the link")}>Read link</button></span></label>
          <label className="col small" style={{ gap: 4 }}><b>Or paste the plan</b>
            <textarea className="input" rows={4} aria-label="Paste your plan" placeholder="Paste from a doc, Notion, an email…" value={text} onChange={(e) => setText(e.target.value)} />
            <span className="row" style={{ gap: 8, justifyContent: "flex-end" }}><button className="btn" disabled={!text.trim() || !!busy} onClick={() => read({ text }, "your text")}>Read text</button></span></label>
          {busy && <div className="row small" style={{ gap: 8 }}><span className="spin" />Reading {busy}… sheets take seconds; anything else is read by your AI, about a minute</div>}
          {err && <div className="small" style={{ color: "var(--er)" }}>{err}{/connect/i.test(err) && <> · <a className="lnk" href="/settings/your-ai">Connect your AI</a></>}</div>}
          <div className="spread"><button className="linkbtn small" onClick={download}>Download a template</button><button className="btn ghost" onClick={onClose}>Cancel</button></div>
        </>}

        {rows && <>
          <div className="pim-scroll">
            {groups.map(({ t, items }) => (
              <section key={t} className="pim-group">
                <header><b>{TYPE_LABEL[t]}</b> <span className="dim small">{items.length} · {TYPE_GOES[t]}</span></header>
                <table className="dt pim-t"><thead><tr><th style={{ width: 28 }} /><th>Keyword</th><th>Title</th><th>Type</th><th>Date</th><th>Check</th><th>From</th></tr></thead>
                  <tbody>{items.map(({ r, i }) => { const c = checks[i]!; return (
                    <tr key={i} className={r.on ? "" : "off"}>
                      <td><input type="checkbox" aria-label={`Add ${r.title || r.keyword}`} checked={r.on} onChange={(e) => set(i, { on: e.target.checked })} /></td>
                      {NOT_WRITTEN.has(r.type) && r.type !== "team" ? <td><span className="tiny dim">No keyword needed</span></td> : <td><input className="input pim-in" aria-label="Keyword" value={r.keyword} onChange={(e) => set(i, { keyword: e.target.value.toLowerCase() })} title={r.keywordGuessed ? "Made from the title: change it if the plan meant another search" : undefined} />{r.keywordGuessed && <div className="tiny dim">from the title</div>}</td>}
                      <td className="small">{r.title || <span className="dim">·</span>}{r.outline.length > 0 && <div className="tiny dim" title={r.outline.join("\n")}>Outline: {r.outline.length} sections</div>}{r.notes && <div className="tiny dim pim-notes" title={r.notes}>{r.notes}</div>}</td>
                      <td><select className="input pim-in" aria-label="Type" value={r.type} onChange={(e) => set(i, { type: e.target.value as ImportType })}>{TYPES.map((x) => <option key={x} value={x}>{TYPE_LABEL[x]}</option>)}</select>{r.label && <div className="tiny dim">Your plan says “{r.label}”</div>}</td>
                      <td><input className="input pim-in" type="date" aria-label="Date" value={r.date} onChange={(e) => set(i, { date: e.target.value })} /></td>
                      <td className="tiny">{c.dup && <div className="pim-warn">{c.dup}</div>}{c.competes && <div className="pim-warn">{c.competes}</div>}{c.improves && <div>{c.improves}</div>}{c.needs.map((n) => <div key={n} className="dim">Needs: {n}</div>)}{!c.dup && !c.competes && !c.improves && !c.needs.length && <span className="dim">Ready</span>}</td>
                      <td className="tiny dim">{r.source}</td>
                    </tr>); })}</tbody></table>
              </section>))}
          </div>
          {err && <div className="small" style={{ color: "var(--er)" }}>{err}</div>}
          <div className="spread">
            <button className="btn ghost" onClick={() => { setRows(null); setVia(null); }}>Back</button>
            <span className="row" style={{ gap: 12 }}>
              <span className="small dim">{(() => { const c = (f: (t: ImportType) => boolean) => picked.filter((r) => f(r.type)).length; const parts = [[c((t) => !NOT_WRITTEN.has(t)), "to write"], [c((t) => t === "social"), "LinkedIn posts"], [c((t) => t === "newsletter"), "for the newsletter"], [c((t) => t === "team"), "for your team"]].filter(([v]) => v) as [number, string][]; return parts.length > 1 ? parts.map(([v, l]) => `${v} ${l}`).join(" · ") : ""; })()}</span>
              <button className="btn primary" disabled={!picked.length} onClick={add}>Add {picked.length} item{picked.length === 1 ? "" : "s"} to plan</button>
            </span>
          </div>
        </>}
      </div>
    </Modal>
  );
}
