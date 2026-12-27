"use client";
import { t, tx, tn } from "@/lib/i18n";

// Pattern 3 · Add many at once: one sheet for every kind of thing (keywords, AI prompts, competitors, accounts,
// people). Paste one per line · Upload a CSV · Suggestions. New and already-there are shown before "Add N". The
// thing's own options (AI engines, country) sit under the box through `options`.
import { RiUpload2Line } from "@remixicon/react";
import { useMemo, useRef, useState, type ReactNode } from "react";
import { Textarea } from "@/components/agent-ui/base/textarea/textarea";
import { cx } from "@/components/agent-ui/utils/cx";

export type AddManyProps = {
  /** "keyword" / "keywords". */
  noun: [string, string];
  /** What's already there (compared without case or extra spaces). */
  existing: string[];
  suggestions?: string[];
  /** The thing's own options under the box (engines, country…). */
  options?: ReactNode;
  /** Said inside Add when adding costs something ("$0.01 a keyword"). */
  price?: string;
  onAdd: (items: string[]) => void;
  onCancel?: () => void;
};

const norm = (s: string) => s.trim().toLowerCase().replace(/\s+/g, " ");

export function AddMany({ noun, existing, suggestions = [], options, price, onAdd, onCancel }: AddManyProps) {
  const [tab, setTab] = useState<"paste" | "csv" | "suggest">("paste");
  const [text, setText] = useState("");
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [file, setFile] = useState<string>();
  const input = useRef<HTMLInputElement>(null);
  const have = useMemo(() => new Set(existing.map(norm)), [existing]);
  const typed = [...new Set([...text.split(/\n|,(?=\s*\S)/).map((s) => s.trim()).filter(Boolean), ...picked])];
  const fresh = typed.filter((t) => !have.has(norm(t)));
  const dupes = typed.length - fresh.length;
  const readCsv = async (f?: File) => {
    if (!f) return;
    const body = await f.text();
    const rows = body.split(/\r?\n/).map((l) => l.split(",")[0]!.replace(/^"|"$/g, "").trim()).filter(Boolean);
    const first = rows[0] && /^(name|keyword|prompt|domain|email|company|account)s?$/i.test(rows[0]) ? rows.slice(1) : rows;
    setFile(t("{file} · {items}", { file: f.name, items: tn(first.length, "{count} {noun}", "{count} {noun}", { noun: tx(first.length === 1 ? noun[0] : noun[1]) }) }));
    setText(first.join("\n")); setTab("paste");
  };
  const tabBtn = (k: typeof tab, l: string) => (
    <button key={k} type="button" aria-pressed={k === "csv" ? undefined : tab === k} onClick={() => (k === "csv" ? input.current?.click() : setTab(k))}
      className={cx("flex h-8 cursor-pointer items-center gap-1.5 rounded-lg px-3 text-[14px] leading-5 font-medium max-lg:h-11", tab === k ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover/60")}>
      {k === "csv" && <RiUpload2Line className="size-4" aria-hidden />}{l}
    </button>
  );
  return (
    <div className="flex flex-col gap-3" data-add-many>
      <div role="group" aria-label={t("How to add")} className="flex gap-1">{tabBtn("paste", t("Paste"))}{tabBtn("csv", t("Upload CSV"))}{suggestions.length > 0 && tabBtn("suggest", t("Suggestions"))}</div>
      <input ref={input} type="file" accept=".csv,text/csv" className="hidden" aria-hidden tabIndex={-1} onChange={(e) => void readCsv(e.target.files?.[0])} />
      {tab === "suggest" ? (
        <div className="flex flex-wrap gap-2">
          {suggestions.map((s) => {
            const on = picked.has(s), there = have.has(norm(s));
            return <button key={s} type="button" aria-pressed={on} disabled={there} onClick={() => setPicked((p) => { const n = new Set(p); if (n.has(s)) n.delete(s); else n.add(s); return n; })}
              className={cx("h-8 cursor-pointer rounded-full px-3 text-[14px] leading-5 max-lg:h-11", there ? "cursor-default bg-background-secondary-default text-text-tertiary" : on ? "bg-background-primary-default text-text-primary ring-2 ring-border-focus-ring" : "bg-background-secondary-default text-text-secondary hover:bg-background-secondary-hover")}>{s}{there ? t(" · already in") : ""}</button>;
          })}
        </div>
      ) : (
        <Textarea aria-label={t("{value1}, one per line", { value1: noun[1] })} value={text} onChange={setText} rows={6} placeholder={t("One {value1} per line", { value1: noun[0] })} />
      )}
      {file && <p className="text-body-2-regular text-text-tertiary">{t("From {file}", { file })}</p>}
      {options && <div className="flex flex-col gap-2">{options}</div>}
      <div className="flex flex-wrap items-center gap-3">
        <button type="button" disabled={!fresh.length} onClick={() => onAdd(fresh)}
          className="flex h-9 cursor-pointer items-center gap-1.5 rounded-full bg-linear-to-b from-accent-500 to-accent-600 px-4 text-body-medium text-white disabled:cursor-default disabled:from-background-tertiary-default disabled:to-background-tertiary-default disabled:text-text-tertiary max-lg:h-11">
          {fresh.length ? tn(fresh.length, "Add {count} {noun}", "Add {count} {noun}", { noun: tx(fresh.length === 1 ? noun[0] : noun[1]) }) : t("Add {noun}", { noun: tx(noun[1]) })}{price && fresh.length > 0 && <span className="text-[12px] font-normal opacity-80">{price}</span>}
        </button>
        {onCancel && <button type="button" onClick={onCancel} className="h-9 cursor-pointer rounded-full px-3 text-body-medium text-text-secondary hover:bg-background-secondary-hover max-lg:h-11">{t("Cancel")}</button>}
        {typed.length > 0 && <span className="text-body-2-regular text-text-tertiary tabular-nums">{dupes ? t("{count} new · {duplicates} already there", { count: fresh.length, duplicates: dupes }) : t("{count} new", { count: fresh.length })}</span>}
      </div>
    </div>
  );
}
