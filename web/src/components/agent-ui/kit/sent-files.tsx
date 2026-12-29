"use client";
// What the person sent with a message: pictures as pictures (click to see one large), other files by name. The
// question carries a line per file for the agent ("Attached: photo.jpg · att-…"); those lines are never shown as words.
import { RiCloseLine, RiFileExcel2Line, RiFileTextLine, RiImageLine } from "@remixicon/react";
import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { isPicture } from "@/lib/fit-picture";
import { t } from "@/lib/i18n";

export type SentFile = { name: string; id: string };
const LINE = /\n+[^\n:]{1,40}: ([^\n]+) · (att-[0-9a-f]{12})(?=\n|$)/g;

/** The words the person typed, and the files that went with them. */
export function splitFiles(text: string): { words: string; files: SentFile[] } {
  const files: SentFile[] = [];
  const words = `\n${text}`.replace(LINE, (_, name: string, id: string) => { files.push({ name, id }); return ""; });
  return { words: words.replace(/^\n/, ""), files };
}

export function SentFiles({ files }: { files: SentFile[] }) {
  const [big, setBig] = useState<SentFile>();
  const [gone, setGone] = useState<string[]>([]);
  useEffect(() => {
    if (!big) return;
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { e.stopPropagation(); setBig(undefined); } };
    window.addEventListener("keydown", esc, true); return () => window.removeEventListener("keydown", esc, true);
  }, [big]);
  const src = (f: SentFile) => `/api/chat/attach/${f.id}`;
  return (
    <div data-sent-files="" className="ms-auto flex max-w-[min(520px,calc(100%-24px))] flex-wrap justify-end gap-2">
      {files.map((f) => {
        const pic = isPicture({ name: f.name, type: "" }) && !gone.includes(f.id);
        const I = isPicture({ name: f.name, type: "" }) ? RiImageLine : /\.(csv|tsv|xlsx?)$/i.test(f.name) ? RiFileExcel2Line : RiFileTextLine;
        return pic ? (
          <button key={f.id} type="button" onClick={() => setBig(f)} aria-label={t("Open {name}", { name: f.name })} className="block min-h-24 min-w-24 cursor-zoom-in overflow-hidden rounded-[20px] bg-background-tertiary-default outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring">
            {/* A fixed height, so the chat doesn't move when the picture arrives. */}
            <img src={src(f)} alt={f.name} onError={() => setGone((g) => [...g, f.id])} className="h-52 w-auto max-w-full object-cover" />
          </button>
        ) : (
          <span key={f.id} className="flex max-w-[260px] items-center gap-2 rounded-xl bg-background-primary-default py-2 ps-2 pe-3">
            <I className="size-[18px] shrink-0 text-foreground-icon-secondary" aria-hidden /><span className="truncate text-[13px] font-medium text-text-primary">{f.name}</span>
          </span>
        );
      })}
      {big && createPortal(
        <div role="dialog" aria-modal="true" aria-label={big.name} onClick={() => setBig(undefined)} className="fixed inset-0 z-[100] flex cursor-zoom-out items-center justify-center bg-black/70 p-8">
          <img src={src(big)} alt={big.name} className="max-h-full max-w-full rounded-lg object-contain" />
          <button type="button" autoFocus aria-label={t("Close")} className="absolute end-5 top-5 flex size-9 cursor-pointer items-center justify-center rounded-full bg-white/90 text-black"><RiCloseLine className="size-5" aria-hidden /></button>
        </div>, document.body)}
    </div>
  );
}

/** A picture waiting in the chat box, small. */
export function Thumb({ file }: { file?: File }) {
  const [url, setUrl] = useState(""); const [bad, setBad] = useState(false);
  useEffect(() => { if (!file || !isPicture(file)) return; const u = URL.createObjectURL(file); setUrl(u); return () => URL.revokeObjectURL(u); }, [file]);
  return url && !bad ? <img src={url} alt="" onError={() => setBad(true)} className="size-8 shrink-0 rounded-lg object-cover" /> : null;
}
