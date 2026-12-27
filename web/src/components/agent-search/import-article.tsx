"use client";
import { t, msg, tx } from "@/lib/i18n";

// Your article, for Bring in (replaces the old new-content YourArticle inside the frame): paste it (headings and lists
// kept when pasted from a doc or a page), upload a file, or read a link (live: the read_page job; demo: a stand-in).
import { useEffect, useState } from "react";
import { Button } from "@/components/agent-ui/base/buttons/button";
import { RunningDot } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { isLive } from "@/lib/mode";
import { pollJobs, startJob } from "@/lib/search-live";
import { fileToBlocks, htmlToBlocks, markdownToBlocks, readerToBlocks } from "@/lib/import-article";
import type { Block, Page } from "@/lib/types";
import { usePrice } from "./ui";
import { takeAttached } from "./attach";

export type Found = { blocks: Block[]; from: NonNullable<Page["imported"]>["from"]; name?: string; title?: string; description?: string; costUsd?: number };
const field = "w-full rounded-xl bg-background-primary-default px-3 text-body-regular text-text-primary ring-1 ring-inset ring-border-button-default outline-none focus:ring-2 focus:ring-border-focus-ring";

export function YourArticle({ keyword, found, onFound, onClear }: { keyword: string; found: Found | null; onFound: (f: Found) => void; onClear: () => void }) {
  const [how, setHow] = useState<"paste" | "file" | "link">(found?.from ?? "paste");
  const [text, setText] = useState(""); const [url, setUrl] = useState("");
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const readPrice = usePrice("search.read_page");
  const fromText = (t: string) => { setText(t); setErr(""); const bl = markdownToBlocks(t); if (bl.length) onFound({ blocks: bl, from: "paste" }); else onClear(); };
  const onPaste = (e: React.ClipboardEvent<HTMLTextAreaElement>) => {
    const html = e.clipboardData.getData("text/html"); const plain = e.clipboardData.getData("text/plain");
    if (!html || text.trim()) return;
    const bl = htmlToBlocks(html); if (!bl.length) return;
    e.preventDefault(); setText(plain || bl.map((b) => b.text).join("\n\n")); setErr(""); onFound({ blocks: bl, from: "paste" });
  };
  const onFile = async (f: File | undefined) => {
    if (!f) return; setErr(""); setBusy(true);
    try { const bl = await fileToBlocks(f.name, await f.arrayBuffer()); if (!bl.length) throw new Error(msg("We found no text in that file.")); onFound({ blocks: bl, from: "file", name: f.name }); }
    catch (e) { onClear(); setErr(t("{value1} Try a .docx, .md or .html file, or paste the text.", { value1: (e as Error).message || t("Couldn't read it.") })); }
    setBusy(false);
  };
  // A file added with the prompt bar's "+" is read at once.
  useEffect(() => { const take = () => { const f = takeAttached("import"); if (f) { setHow("file"); void onFile(f); } }; take(); window.addEventListener("agent-search:attached", take); return () => window.removeEventListener("agent-search:attached", take); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const readLink = async () => {
    const u = url.trim(); if (!/^https?:\/\/\S+\.\S+/.test(u)) { setErr(t("Paste the full address, starting with https://")); return; }
    setErr(""); setBusy(true); onClear();
    try {
      if (!isLive()) {
        const { demoDraft } = await import("@/lib/demo-lazy"); const { pageKind } = await import("@/lib/search-kit");
        await new Promise((r) => setTimeout(r, 1200)); // ui-timer: demo reading pause
        const textValue = keyword ? keyword.replace(/^./, (c) => c.toUpperCase()) : t("Your article");
        onFound({ blocks: demoDraft(keyword || msg("contract management"), textValue, [], pageKind(keyword || msg("contract management"))).blocks.filter((b) => !b.text.startsWith("[")), from: "link", name: u });
        return;
      }
      const j = await startJob("import", `link:${u}`.slice(0, 200), { url: u });
      if ("error" in j) { setErr(j.error); return; }
      for (let i = 0; i < 60; i++) {
        await new Promise((r) => setTimeout(r, 1500)); // ui-timer: live only, waits between job checks (Phase B: the live channel says when)
        const r = (await pollJobs([j.id]))?.[0];
        if (!r || r.status === "queued" || r.status === "running") continue;
        if (r.status !== "done") { setErr(r.error ?? t("Couldn't read that page. Paste the text instead.")); return; }
        const bl = readerToBlocks(String(r.result?.text ?? ""));
        if (!bl.length) { setErr(t("We found no article text at that link. Paste the text instead.")); return; }
        onFound({ blocks: bl, from: "link", name: u, title: r.result?.title, description: r.result?.description, costUsd: r.costUsd });
        return;
      }
      setErr(t("Still reading after a minute and a half. Try again, or paste the text."));
    } finally { setBusy(false); }
  };
  return (
    <div className="flex flex-col gap-3">
      <div role="tablist" aria-label={t("How")} className="flex gap-1">
        {([["paste", t("Paste")], ["file", t("Upload a file")], ["link", t("From a link")]] as const).map(([k, l]) => (
          <button key={k} type="button" role="tab" aria-selected={how === k} onClick={() => { setHow(k); setErr(""); }} className={cx("flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium max-lg:h-11", how === k ? "bg-background-tertiary-default text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(l)}</button>
        ))}
      </div>
      {how === "paste" && <textarea aria-label={t("Your article")} rows={9} placeholder={t("Paste your article. Headings and lists come with it when you paste from a doc or a web page; Markdown works too.")} value={text} onPaste={onPaste} onChange={(e) => fromText(e.target.value)} className={cx(field, "py-2.5")} />}
      {how === "file" && <label className="flex flex-col gap-1.5"><input aria-label={t("Upload your article")} type="file" accept=".docx,.md,.markdown,.txt,.html,.htm" disabled={busy} onChange={(e) => void onFile(e.target.files?.[0])} className={cx(field, "h-11 py-2 lg:h-10")} /><span className="text-body-2-regular text-text-tertiary">{t("Word (.docx), Markdown, text or HTML")}</span></label>}
      {how === "link" && (
        <div className="flex flex-col gap-2 sm:flex-row">
          <input inputMode="url" spellCheck={false} autoCapitalize="none" autoCorrect="off" aria-label={t("Link to your article")} placeholder="https://…" value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && url.trim() && !busy) void readLink(); }} className={cx(field, "h-11 lg:h-10")} />
          <Button size="small" variant="secondary" disabled={!url.trim() || busy} onClick={() => void readLink()}>{busy ? t("Reading…") : t("Read the page")}{!busy && readPrice !== "" && <span className="ms-1.5 opacity-70">{readPrice}</span>}</Button>
        </div>
      )}
      {busy && how === "file" && <p className="flex items-center gap-2 text-body-2-regular text-text-tertiary"><RunningDot />{t("Reading the file…")}</p>}
      {err && <p role="alert" className="text-body-2-regular text-text-secondary">{tx(err)}</p>}
    </div>
  );
}
