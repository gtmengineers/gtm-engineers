"use client";
// "+ New content" wizard. First choice: write a new page, or bring an article you already have.
// New page: 1 keyword (with suggestions, volume and difficulty), location and folder · 2 content type · 3 context and
// instructions · 4 writing mode; creating it starts the brief (paid, said on the button).
// Already have it: 1 keyword, location, folder · 2 your article (paste, upload or a link) → straight to In review, with
// the editor, guidelines and Content Score. No research and no writing.
import { useRouter } from "next/navigation";
import { useMemo, useState } from "react";
import { scoreOwnKeyword } from "@/lib/search-kit";
import { act, useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";
import { pollJobs, startJob } from "@/lib/search-live";
import { fileToBlocks, htmlToBlocks, markdownToBlocks, readerToBlocks, shapeImport } from "@/lib/import-article";
import type { Block, Page } from "@/lib/types";
import { KD } from "./table";
import { fmt, Modal } from "./shell";
import { SearchCost } from "./search-cost";

const COUNTRIES = ["United States", "United Kingdom", "Canada", "Australia", "Ireland", "India", "Germany", "France", "Netherlands", "Spain", "Singapore"];
const LANGUAGES = ["English", "German", "French", "Dutch", "Spanish"];
const TEMPLATES: [string, string][] = [["SERP based", "Follows what the top pages do (recommended)"], ["Blog post", "A practical article"], ["How-to guide", "Step by step"], ["Comparison", "X vs Y, or alternatives"], ["Listicle", "The best X for Y"], ["Product page", "What you sell, for buyers"], ["Landing page", "One offer, one action"]];

export type Found = { blocks: Block[]; from: NonNullable<Page["imported"]>["from"]; name?: string; title?: string; description?: string; costUsd?: number };

export function NewContent({ onClose, initial = "" }: { onClose: () => void; initial?: string }) {
  const s = useStore(); const router = useRouter();
  const [path, setPath] = useState<"new" | "have" | null>(null);
  const [step, setStep] = useState(0);
  const [kw, setKw] = useState(initial); const [folder, setFolder] = useState("");
  const [template, setTemplate] = useState("SERP based");
  const [brand, setBrand] = useState(true); const [instructions, setInstructions] = useState(""); const [urls, setUrls] = useState("");
  const [self, setSelf] = useState(false);
  const [country, setCountry] = useState(s.context?.country ?? "United States"); const [language, setLanguage] = useState(s.context?.language ?? "English");
  const [found, setFound] = useState<Found | null>(null);
  const [title, setTitle] = useState(""); const [meta, setMeta] = useState("");
  const folders = [...new Set(s.pages.map((p) => p.folder).filter(Boolean))] as string[];
  const sugg = useMemo(() => {
    const k = kw.trim().toLowerCase(); if (k.length < 3) return [];
    const pool = [...s.candidates, scoreOwnKeyword(k)].filter((c) => c.keyword.includes(k.split(" ")[0]!) && !s.pages.some((p) => p.keyword === c.keyword && p.state !== "stopped"));
    return pool.filter((c, i, a) => a.findIndex((x) => x.keyword === c.keyword) === i).slice(0, 6);
  }, [kw, s.candidates, s.pages]);
  const picked = s.candidates.find((c) => c.keyword === kw.trim().toLowerCase()) ?? (kw.trim() ? scoreOwnKeyword(kw) : null);
  const market = { country, language };
  const create = () => { const id = act.newContent({ keyword: kw, template, folder, instructions: brand ? instructions : `${instructions} (Brand Kit off)`, sourceUrls: urls.split(/\s+/).slice(0, 5), selfWrite: self, market }); onClose(); router.push(`/content/${id}`); };
  const shaped = found ? shapeImport(found.blocks, { title: found.title, description: found.description, keyword: kw }) : null;
  const take = (f: Found) => { const sh = shapeImport(f.blocks, { title: f.title, description: f.description, keyword: kw }); setFound(f); setTitle(sh.title); setMeta(sh.meta); };
  const bring = () => { if (!shaped || !found) return; const id = act.importContent({ keyword: kw, market, folder, title: title.trim() || shaped.title, meta, blocks: shaped.blocks, from: found.from, name: found.name, costUsd: found.costUsd }); onClose(); router.push(`/content/${id}`); };
  const steps = path === "have" ? ["Keyword", "Your article"] : ["Keyword", "Content type", "Context and instructions", "Writing mode"];
  const last = steps.length;
  return (
    <Modal onClose={onClose}>
      <div className="ncwiz">
      <div className="col" style={{ gap: 2 }}>{step > 0 && <span className="tiny dim">Step {step} of {last} · {steps[step - 1]}</span>}<h2 style={{ margin: 0 }}>New content</h2></div>

      {step === 0 && <div className="grid2">
        <button className="tpl" onClick={() => { setPath("new"); setStep(1); }}><b>Write a new page</b><span className="tiny dim">We read the top 10 and build a brief, then your AI writes it for your review.</span></button>
        <button className="tpl" onClick={() => { setPath("have"); setStep(1); }}><b>I already have it</b><span className="tiny dim">Paste it, upload a file or add a link. It opens in the editor with the Content Score.</span></button>
      </div>}

      {step === 1 && <div className="col" style={{ gap: 12 }}>
        <label className="col small" style={{ gap: 4 }}><b>Main keyword</b><input aria-label="Main keyword" autoFocus className="input" placeholder="Keyword" title={path === "have" ? "The search this page should rank for: the Content Score measures it against that search's top pages" : undefined} value={kw} onChange={(e) => setKw(e.target.value)} /></label>
        {sugg.length > 0 && <div className="tcard"><table className="dt"><thead><tr><th>Suggestions</th><th className="num">Searches/mo</th><th className="num">KD</th><th /></tr></thead><tbody>{sugg.map((c) => <tr key={c.keyword} className="click" onClick={() => setKw(c.keyword)}><td><span className="kwlink">{c.keyword}</span></td><td className="num">{fmt(c.volume)}</td><td className="num"><KD kd={c.kd} /></td><td className="tiny dim">{c.keyword === kw.trim().toLowerCase() ? "✓ selected" : "use"}</td></tr>)}</tbody></table></div>}
        <div className="grid2"><label className="col small" style={{ gap: 4 }}><b>Country to rank in</b><select aria-label="Country to rank in" className="input" value={country} onChange={(e) => setCountry(e.target.value)}>{[...new Set([s.context?.country ?? "United States", ...COUNTRIES])].map((c) => <option key={c}>{c}</option>)}</select></label>
          <label className="col small" style={{ gap: 4 }}><b>Language</b><select aria-label="Language" className="input" value={language} onChange={(e) => setLanguage(e.target.value)}>{[...new Set([s.context?.language ?? "English", ...LANGUAGES])].map((l) => <option key={l}>{l}</option>)}</select></label></div>
        <label className="col small" style={{ gap: 4 }}><b>Folder <span className="dim" style={{ fontWeight: 400 }}>· optional</span></b><input aria-label="Folder" className="input" list="folders" placeholder="Name" value={folder} onChange={(e) => setFolder(e.target.value)} /><datalist id="folders">{folders.map((f) => <option key={f} value={f} />)}</datalist></label>
      </div>}

      {path === "have" && step === 2 && <YourArticle keyword={kw.trim().toLowerCase()} found={found} onFound={take} onClear={() => setFound(null)} />}
      {path === "have" && step === 2 && shaped && <div className="col" style={{ gap: 10 }}>
        <div className="small"><b>Found</b> <span className="dim">· {fmt(shaped.words)} words · {shaped.sections} section{shaped.sections === 1 ? "" : "s"}{shaped.blocks.some((b) => b.kind === "image") ? ` · ${shaped.blocks.filter((b) => b.kind === "image").length} image spots` : ""}</span></div>
        <label className="col small" style={{ gap: 4 }}><span className="spread"><b>Title</b><span className="tiny dim">{title.length}/60</span></span><input aria-label="Title" className="input" value={title} onChange={(e) => setTitle(e.target.value)} /></label>
        <label className="col small" style={{ gap: 4 }}><span className="spread"><b>Description</b><span className="tiny dim">{meta.length}/160</span></span><textarea aria-label="Description" className="input" rows={2} value={meta} onChange={(e) => setMeta(e.target.value)} /></label>
      </div>}

      {path === "new" && step === 2 && <div className="grid3">{TEMPLATES.map(([t, d]) => <button key={t} className={`tpl ${template === t ? "on" : ""}`} onClick={() => setTemplate(t)}><b>{t}</b><span className="tiny dim">{d}</span></button>)}</div>}

      {path === "new" && step === 3 && <div className="col" style={{ gap: 12 }}>
        <div className="well small"><b>Ranking content:</b> the top 10 for “{kw}” in {country}, read when the brief is built<SearchCost />. You can choose which ones set the targets in the editor (⚙).</div>
        <label className="row small"><input type="checkbox" checked={brand} onChange={(e) => setBrand(e.target.checked)} /> Use your Brand Kit (what you sell, who buys, product facts, examples)</label>
        <div className="small"><b>Voice:</b> {(s.context?.tones ?? ["Plain", "Expert"]).join(", ")}{s.context?.voice ? ` · ${s.context.voice}` : ""}</div>
        <div className="small"><b>Word count:</b> set from the top pages when the brief is built{picked ? ` (usually ${fmt(1400 + (picked.kd * 20))}–${fmt(2200 + picked.kd * 20)} for a search like this)` : ""}.</div>
        <label className="col small" style={{ gap: 4 }}><b>Notes for Claude <span className="dim" style={{ fontWeight: 400 }}>· optional</span></b><textarea aria-label="Notes for Claude" className="input" rows={3} placeholder="Write your notes" value={instructions} onChange={(e) => setInstructions(e.target.value)} /></label>
        <label className="col small" style={{ gap: 4 }}><b>Sources to use <span className="dim" style={{ fontWeight: 400 }}>· optional, up to 5 links</span></b><input aria-label="Sources to use" className="input" placeholder="https://… one per space" value={urls} onChange={(e) => setUrls(e.target.value)} /></label>
      </div>}

      {path === "new" && step === 4 && <div className="grid2">
        <button className={`tpl ${!self ? "on" : ""}`} onClick={() => setSelf(false)}><b>Claude writes it</b><span className="tiny dim">{s.connections.claude ? "Your connected Claude writes the draft from the brief in a few minutes. You review it before anything goes out." : "Your Claude isn't connected yet: the brief is built now and the draft waits until you connect it."}</span></button>
        <button className={`tpl ${self ? "on" : ""}`} onClick={() => setSelf(true)}><b>Write it yourself</b><span className="tiny dim">An empty draft laid out from the outline, with the live Content Score and guidelines beside it.</span></button>
      </div>}

      <div className="spread"><button className="btn ghost" onClick={() => (step === 0 ? onClose() : step === 1 ? (setStep(0), setPath(null)) : setStep(step - 1))}>{step === 0 ? "Cancel" : "Back"}</button>
        {step === 0 ? null
          : step < last ? <button className="btn primary" disabled={step === 1 && !kw.trim()} onClick={() => setStep(step + 1)}>Next: {steps[step]}</button>
          : path === "have" ? <button className="btn primary" disabled={!shaped || !kw.trim()} onClick={bring}>Open it in the editor</button>
          : <button className="btn primary" title="Reads the top 10 for your keyword and builds the brief" onClick={create}>Create and build the brief<SearchCost /></button>}</div>
      </div>
    </Modal>
  );
}

/** Your article: paste it (formatting kept when you paste from a doc or a web page), upload a file, or a link we read. */
export function YourArticle({ keyword, found, onFound, onClear }: { keyword: string; found: Found | null; onFound: (f: Found) => void; onClear: () => void }) {
  const [how, setHow] = useState<"paste" | "file" | "link">(found?.from ?? "paste");
  const [text, setText] = useState(""); const [url, setUrl] = useState("");
  const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const fromText = (t: string) => { setText(t); setErr(""); const bl = markdownToBlocks(t); if (bl.length) onFound({ blocks: bl, from: "paste" }); else onClear(); };
  const onPaste = (e: React.ClipboardEvent<HTMLTextAreaElement>) => {
    // Pasted from a doc or a page into an empty box: its headings and lists come with it (the HTML on the clipboard).
    const html = e.clipboardData.getData("text/html"); const plain = e.clipboardData.getData("text/plain");
    if (!html || text.trim()) return;
    const bl = htmlToBlocks(html); if (!bl.length) return;
    e.preventDefault(); setText(plain || bl.map((b) => b.text).join("\n\n")); setErr(""); onFound({ blocks: bl, from: "paste" });
  };
  const onFile = async (f: File | undefined) => {
    if (!f) return; setErr(""); setBusy(true);
    try { const bl = await fileToBlocks(f.name, await f.arrayBuffer()); if (!bl.length) throw new Error("We found no text in that file."); onFound({ blocks: bl, from: "file", name: f.name }); }
    catch (e) { onClear(); setErr((e as Error).message || "We couldn't read that file. Paste the text instead."); }
    setBusy(false);
  };
  const readLink = async () => {
    const u = url.trim(); if (!/^https?:\/\/\S+\.\S+/.test(u)) { setErr("Paste the full address, starting with https://"); return; }
    setErr(""); setBusy(true); onClear();
    try {
      if (!isLive()) {
        // Demo: a stand-in article (the demo never reads the web).
        const { demoDraft } = await import("@/lib/demo-lazy"); const { pageKind } = await import("@/lib/search-kit");
        await new Promise((r) => setTimeout(r, 1200));
        const t = keyword ? keyword.replace(/^./, (c) => c.toUpperCase()) : "Your article";
        onFound({ blocks: demoDraft(keyword || "contract management", t, [], pageKind(keyword || "contract management")).blocks.filter((b) => !b.text.startsWith("[")), from: "link", name: u });
        return;
      }
      const j = await startJob("import", `link:${u}`.slice(0, 200), { url: u });
      if ("error" in j) { setErr(j.error); return; }
      for (let i = 0; i < 60; i++) {
        await new Promise((r) => setTimeout(r, 1500));
        const r = (await pollJobs([j.id]))?.[0];
        if (!r || r.status === "queued" || r.status === "running") continue;
        if (r.status !== "done") { setErr(r.error ?? "We couldn't read that page. Paste the text instead."); return; }
        const bl = readerToBlocks(String(r.result?.text ?? ""));
        if (!bl.length) { setErr("We found no article text at that link. Paste the text instead."); return; }
        onFound({ blocks: bl, from: "link", name: u, title: r.result?.title, description: r.result?.description, costUsd: r.costUsd });
        return;
      }
      setErr("Still reading after a minute and a half. Try again, or paste the text.");
    } finally { setBusy(false); }
  };
  return (
    <div className="col" style={{ gap: 10 }}>
      <div className="tabs" style={{ alignSelf: "flex-start" }} role="tablist">
        {([["paste", "Paste"], ["file", "Upload a file"], ["link", "From a link"]] as const).map(([k, l]) => <button key={k} role="tab" aria-selected={how === k} className={how === k ? "on" : ""} onClick={() => { setHow(k); setErr(""); }}>{l}</button>)}
      </div>
      {how === "paste" && <textarea aria-label="Your article" className="input" rows={9} autoFocus placeholder="Paste your article. Headings and lists come with it when you paste from a doc or a web page; Markdown works too." value={text} onPaste={onPaste} onChange={(e) => fromText(e.target.value)} />}
      {how === "file" && <label className="col small" style={{ gap: 4 }}><input aria-label="Upload your article" type="file" className="input" accept=".docx,.md,.markdown,.txt,.html,.htm" disabled={busy} onChange={(e) => void onFile(e.target.files?.[0])} /><span className="tiny dim">Word (.docx), Markdown, text or HTML</span></label>}
      {how === "link" && <div className="row" style={{ flexWrap: "nowrap" }}>
        <input aria-label="Link to your article" className="input grow" placeholder="https://…" value={url} onChange={(e) => setUrl(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && url.trim() && !busy) void readLink(); }} />
        <button className="btn" disabled={!url.trim() || busy} onClick={() => void readLink()}>{busy ? <><span className="spin" />Reading…</> : <>Read the page<SearchCost kind="readPage" /></>}</button>
      </div>}
      {busy && how === "file" && <span className="small dim"><span className="spin" /> Reading the file…</span>}
      {err && <p className="small errtext">{err}</p>}
    </div>
  );
}
