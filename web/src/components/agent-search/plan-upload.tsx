"use client";
import { t, tx, tn } from "@/lib/i18n";

// Upload a plan, in the kit (replaces the old plan-import modal inside the frame). Step 1: a file, a link or pasted text
// (POST /api/search/plan-import, as before). Step 2: every row with its type, keyword, date and checks (duplicates,
// pages it would compete with); fix or untick, then one button adds them. LinkedIn rows go to the LinkedIn agent's
// posts, newsletter rows to the next issue, the rest to Search's plan.
import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { Checkbox } from "@/components/agent-ui/base/checkbox/checkbox";
import { Status, useFrame } from "@/components/agent-ui/kit";
import { Skeleton } from "@/components/agent-frame/ui";
import { cx } from "@/components/agent-ui/utils/cx";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { checkRow, NOT_WRITTEN, TYPE_LABEL, type ImportRow, type ImportType } from "@/lib/plan-import";
import { gtm } from "@/lib/gtm";
import { PanelTitle, Quiet } from "./ui";
import { takeAttached } from "./attach";

import { live } from "./live";
const TYPES = Object.keys(TYPE_LABEL) as ImportType[];
const ACCEPT = ".csv,.tsv,.txt,.md,.xlsx,.xlsm,.docx,.pptx,.pdf,.png,.jpg,.jpeg,.webp";
const TEMPLATE = "Type,Keyword,Title,Page to improve,Publish date,Outline,Notes\nBlog post,contract renewal reminders,How to never miss a contract renewal,,2026-12-08,What a renewal reminder is; Setting 90/60/30 day alerts; Who owns renewals,For legal ops leads\n";
const field = "h-11 min-w-0 rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring lg:h-10";
type Row = ImportRow & { on: boolean };

export function PlanUpload({ onAdded }: { onAdded?: (n: number) => void }) {
  const s = useStore(); const { openArtifact } = useFrame();
  const [rows, setRows] = useState<Row[] | null>(null);
  const [via, setVia] = useState<{ via: string; label: string } | null>(null);
  const [busy, setBusy] = useState(""); const [err, setErr] = useState(""); const [notRead, setNotRead] = useState<{ name: string; why: string }[]>([]); const [added, setAdded] = useState(0);
  const [link, setLink] = useState(""); const [text, setText] = useState("");
  const file = useRef<HTMLInputElement>(null);
  // Several files go ten at a time (what one request carries); every one is read, or named with why it wasn't.
  const read = async (body: FormData[] | { link?: string; text?: string }, what: string) => {
    setErr(""); setNotRead([]); setBusy(what);
    try {
      const all: ImportRow[] = []; const missed: { name: string; why: string }[] = []; const labels: string[] = [];
      let via = "table"; let failed = ""; let ok = false;
      for (const part of Array.isArray(body) ? body : [body]) {
        const r = await live("search.live.planImport", part instanceof FormData ? { form: part } : part);
        const j = r.body ?? {};
        missed.push(...(j.notRead ?? []));
        if (!r.ok) {
          failed ||= j.error ?? t("Couldn't read it. Try again.");
          if (part instanceof FormData && !j.notRead) missed.push(...part.getAll("file").map((f) => ({ name: (f as File).name, why: j.error ?? "" })));
          continue;
        }
        ok = true; all.push(...(j.rows ?? [])); if (j.via === "ai") via = "ai"; if (j.label) labels.push(j.label);
      }
      setNotRead(ok || missed.length > 1 ? missed : []);
      if (!ok) { setErr(failed); return; }
      setRows(all.map((x) => ({ ...x, on: !checkRow(x, s, all).dup })));
      setVia({ via, label: labels.join(", ") });
    } catch { setErr(t("Couldn't read it. Try again.")); } finally { setBusy(""); }
  };
  const upload = (files: FileList | null) => { if (!files?.length) return; const parts: FormData[] = []; [...files].forEach((x, i) => { if (i % 10 === 0) parts.push(new FormData()); parts.at(-1)!.append("file", x); }); void read(parts, files.length > 1 ? t("{value1} files", { value1: files.length }) : files[0]!.name); };
  const set = (i: number, patch: Partial<Row>) => setRows((rs) => rs!.map((r, n) => (n === i ? { ...r, ...patch, ...(patch.keyword !== undefined ? { keywordGuessed: false } : {}) } : r)));
  const checks = useMemo(() => (rows ?? []).map((r) => checkRow(r, s, rows ?? [])), [rows, s]);
  const picked = (rows ?? []).filter((r) => r.on && (r.keyword.trim() || NOT_WRITTEN.has(r.type)));
  const add = () => {
    const list = picked.map(({ on: _on, ...r }) => r);
    const item = (r: ImportRow) => ({ title: r.title || r.keyword, date: r.date || null, notes: [r.outline.join("; "), r.notes].filter(Boolean).join("\n") || null, source: r.source || null });
    const sent = gtm.fromPlan(list.filter((r) => r.type === "social").map(item)) + gtm.nlFromPlan(list.filter((r) => r.type === "newsletter").map(item));
    const n = sent + act.importPlan(list.filter((r) => r.type !== "social" && r.type !== "newsletter"), sent);
    if (n) { setAdded(n); onAdded?.(n); } else setErr(t("Nothing new to add: those are already in your plan."));
  };
  // A file added with the prompt bar's "+" is read at once.
  useEffect(() => { const take = () => { const f = takeAttached("upload"); if (f) { const d = new DataTransfer(); d.items.add(f); upload(d.files); } }; take(); window.addEventListener("agent-search:attached", take); return () => window.removeEventListener("agent-search:attached", take); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const download = () => { const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([TEMPLATE], { type: "text/csv" })); a.download = "content-plan-template.csv"; a.click(); };
  if (added) return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Upload a plan")} sub={tn(added, "Added {count} item to your plan", "Added {count} items to your plan")} right={<Button size="small" onClick={() => openArtifact("plan")}>{t("Open the plan")}</Button>} />
      <div className="flex gap-2"><Quiet onClick={() => { setRows(null); setAdded(0); }}>{t("Upload another")}</Quiet></div>
    </div>
  );
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Upload a plan")} sub={rows ? t("{value1} found in {value2}{value3} · titles cleaned into keywords", { value1: rows.length, value2: via?.label, value3: via?.via === "ai" ? t(" · read by your AI") : "" }) : t("A sheet, a document, a link or pasted text")}
        right={rows ? <Button size="small" disabled={!picked.length} onClick={add}>{tn(picked.length, "Add {count} item to the plan", "Add {count} items to the plan")}</Button> : undefined} />
      {notRead.length > 0 && <div role="status" className="flex flex-col gap-1 rounded-2xl bg-background-secondary-default p-3 text-body-2-regular text-text-secondary">
        <span className="text-body-2-medium">{tn(notRead.length, "{count} file wasn't read", "{count} files weren't read")}</span>
        {notRead.map((f, i) => <span key={i} className="break-words">{f.name}{f.why && <> · {tx(f.why)}</>}</span>)}
      </div>}
      {!rows && <>
        <div className="flex flex-col items-start gap-2 rounded-2xl bg-background-secondary-default p-3">
          <p className="text-body-regular text-text-secondary">{t("Sheet, Excel, CSV, PDF, Word, PowerPoint or a picture")}</p>
          <Button size="small" disabled={!!busy} onClick={() => file.current?.click()}>{t("Choose a file")}</Button>
          <input ref={file} type="file" hidden multiple accept={ACCEPT} onChange={(e) => upload(e.target.files)} />
        </div>
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <span className="text-body-2-medium text-text-secondary">{t("Or a link")}</span>
          <div className="flex flex-col gap-2 sm:flex-row"><input aria-label={t("Link to your plan")} className={cx(field, "flex-1")} placeholder={t("Google Sheet, Doc or Slides shared with anyone with the link")} value={link} onChange={(e) => setLink(e.target.value)} /><Button size="small" variant="secondary" disabled={!link.trim() || !!busy} onClick={() => void read({ link }, t("the link"))}>{t("Read the link")}</Button></div>
        </div>
        <div className="flex flex-col gap-2 rounded-2xl bg-background-secondary-default p-3">
          <span className="text-body-2-medium text-text-secondary">{t("Or paste it")}</span>
          <textarea aria-label={t("Paste your plan")} rows={4} placeholder={t("Paste from a doc, Notion, an email…")} value={text} onChange={(e) => setText(e.target.value)} className="rounded-xl bg-background-primary-default px-3 py-2.5 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring" />
          <div><Button size="small" variant="secondary" disabled={!text.trim() || !!busy} onClick={() => void read({ text }, t("your text"))}>{t("Read the text")}</Button></div>
        </div>
        {busy && <div className="flex flex-col gap-2"><p className="text-body-2-regular text-text-secondary">{t("Reading {busy} · sheets take seconds; anything else is read by your AI, about a minute", { busy })}</p><Skeleton rows={2} /></div>}
        {err && <p role="alert" className="text-body-2-regular text-text-secondary">{tx(err)}{/connect/i.test(err) && <> <button type="button" className="font-medium underline" onClick={() => openArtifact("ai-connect")}>{t("Connect your AI")}</button></>}</p>}
        <Quiet onClick={download}>{t("Download a template")}</Quiet>
      </>}
      {rows && <>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
          {rows.map((r, i) => { const c = checks[i]!; return (
            <div key={i} className={cx("flex min-h-[60px] flex-wrap items-start gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0", !r.on && "opacity-60")}>
              <Checkbox isSelected={r.on} onChange={(v) => set(i, { on: v })} aria-label={t("Add {value1}", { value1: r.title || r.keyword })} className="mt-1" />
              <span className="flex min-w-0 flex-1 flex-col gap-1">
                {NOT_WRITTEN.has(r.type) && r.type !== "team" ? <span className="text-body-medium text-text-primary">{r.title || r.keyword}</span>
                  : <input aria-label={t("Keyword")} value={r.keyword} onChange={(e) => set(i, { keyword: e.target.value.toLowerCase() })} className="h-9 rounded-lg bg-background-primary-default px-2.5 text-body-medium text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring" />}
                <span className="text-body-2-regular text-text-tertiary">{r.title && !NOT_WRITTEN.has(r.type) ? t("From “{value1}”", { value1: r.title }) : r.source}</span>
                {(c.dup || c.competes) && <span className="text-body-2-regular text-text-secondary">{c.dup || c.competes}</span>}
              </span>
              <span className="flex shrink-0 flex-col items-end gap-1"><Status size="sm" tone={r.type === "social" || r.type === "newsletter" ? "neutral" : "neutral"}>{r.type === "social" ? t("To LinkedIn") : r.type === "newsletter" ? t("To Newsletter") : TYPE_LABEL[r.type]}</Status><input type="date" aria-label={t("Date")} value={r.date} onChange={(e) => set(i, { date: e.target.value })} className="h-8 rounded-lg bg-transparent px-1 text-body-2-regular tabular-nums text-text-tertiary outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring" /></span>
            </div>
          ); })}
        </div>
        {err && <p role="alert" className="text-body-2-regular text-text-secondary">{tx(err)}</p>}
        <div className="flex flex-wrap items-center gap-2"><Quiet onClick={() => { setRows(null); setVia(null); setNotRead([]); }}>{t("Back")}</Quiet></div>
        <p className="text-body-2-regular text-text-tertiary">{t("LinkedIn and newsletter rows go to those agents as ideas; nothing posts or sends.")}</p>
      </>}
    </div>
  );
}
/* `TYPES` kept for the type picker Phase B adds back; the row's type shows as a tag today. */
export const PLAN_TYPES = TYPES;
