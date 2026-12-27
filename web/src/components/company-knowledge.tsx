"use client";
// Company › Knowledge: files and Drive folders your agents can quote; the Knowledge tab holds everything agents know:
// these sources and what they learned.
import { useEffect, useRef, useState } from "react";
import { Empty, Section, Skel, Status } from "@/components/ui";
import { Icon } from "@/components/icons";
import { act, useLoaded, useStore } from "@/lib/store";
import { me } from "@/lib/access";
import { ToolLogo } from "@/components/tool-logo";
import { KNOW_ACCEPT, KNOW_KINDS, checkDriveLink, checkFile, factsFor, guessKind, knowledgeMemories, seedKnowledge, type KnowKind, type KnowSource } from "@/lib/brain";

export function KnowledgeFiles() {
  const s = useStore(); const loaded = useLoaded(); const list = s.knowledge ?? [];
  const [link, setLink] = useState(""); const [err, setErr] = useState<string[]>([]); const [adding, setAdding] = useState(false);
  const file = useRef<HTMLInputElement>(null);
  const [, tick] = useState(0);
  const by = (me(s).email?.split("@")[0] ?? "you").replace(/^\w/, (x) => x.toUpperCase());
  useEffect(() => { if (loaded && !s.knowledge && s.context) act.knowSeed(seedKnowledge(by)); }, [loaded, s.knowledge, s.context, by]);
  // Re-render while anything is reading, then hand finished sources' facts to the Brain.
  const reading = list.some((k) => k.readyAt > Date.now());
  useEffect(() => { act.knowSync(knowledgeMemories); if (!reading) return; const t = setInterval(() => { tick((x) => x + 1); act.knowSync(knowledgeMemories); }, 700); return () => clearInterval(t); }, [reading, list.length, s.brain]); // local-only
  const removed = s.knowRemoved && Date.now() - s.knowRemoved.at < 10000 ? s.knowRemoved : null;
  useEffect(() => { if (!s.knowRemoved) return; const t = setTimeout(() => tick((x) => x + 1), 10000); return () => clearTimeout(t); }, [s.knowRemoved]);

  const stamp = () => new Date().toISOString().slice(0, 10);
  const uid = () => `kn-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
  async function onFiles(files: FileList | null) {
    if (!files?.length) return;
    const errs: string[] = [];
    for (const f of Array.from(files)) {
      const bad = checkFile(f); if (bad) { errs.push(bad); continue; }
      const ext = (f.name.split(".").pop() ?? "").toLowerCase();
      // Text files only: a plain-text excerpt (never HTML), with control characters stripped.
      const excerpt = ext === "txt" || ext === "md" ? (await f.slice(0, 2000).text()).replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f]/g, "").replace(/\s+/g, " ").trim().slice(0, 400) : undefined;
      const name = f.name.slice(0, 160); const kind = guessKind(name);
      const k: KnowSource = { id: uid(), via: "upload", name, ext, size: f.size, kind, addedBy: by, at: stamp(), readyAt: Date.now() + 2500, excerpt, facts: [] };
      k.facts = factsFor(k); act.knowAdd(k);
    }
    setErr(errs); if (file.current) file.current.value = "";
  }
  function onLink() {
    const r = checkDriveLink(link);
    if (!r.ok) { setErr([r.error]); return; }
    if (list.some((k) => k.url === r.url)) { setErr(["Already added"]); return; }
    const files = r.ext === "folder" ? 12 : 1;
    const k: KnowSource = { id: uid(), via: r.via, name: r.name, ext: r.ext, files, url: r.url, kind: "other", addedBy: by, at: stamp(), readyAt: Date.now() + 3000, facts: [] };
    k.facts = factsFor(k); act.knowAdd(k); setLink(""); setErr([]); setAdding(false);
  }
  const size = (b?: number) => (b == null ? "" : b > 1e6 ? `${(b / 1e6).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1e3))} KB`);
  const when = (d: string) => new Date(d).toLocaleDateString("en-US", { day: "numeric", month: "short" });

  return (
    <Section title={<span title="Case studies, decks, product docs and pricing your agents can quote, always with a link">Knowledge <span className="dim">{list.length}</span></span>}
      action={<span className="row" style={{ gap: 8 }}>
        <button className="btn small" onClick={() => { setAdding(!adding); setErr([]); }}>Add a Drive link</button>
        <button className="btn small" onClick={() => file.current?.click()}>Upload files</button>
        <input ref={file} type="file" accept={KNOW_ACCEPT} multiple hidden onChange={(e) => onFiles(e.target.files)} />
      </span>}>
      <div className="col" style={{ gap: 12 }}>
        {adding && <div className="formbox knlink">
          <div className="row" style={{ gap: 8 }}>
            <input aria-label="https://drive.google.com/… or https://…sharepoint.com/" className="input grow" autoFocus placeholder="https://drive.google.com/… or https://…sharepoint.com/…" value={link} onChange={(e) => setLink(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") onLink(); if (e.key === "Escape") setAdding(false); }} />
            <button className="btn small primary" disabled={!link.trim()} onClick={onLink}>Connect</button>
          </div>
          <span className="tiny dim">Google Drive or Microsoft OneDrive / SharePoint · signs in with your own account · read only</span>
        </div>}
        {err.length > 0 && <div className="col" style={{ gap: 2 }}>{err.map((e) => <span key={e} className="small" style={{ color: "var(--bad)" }}>{e}</span>)}</div>}
        {removed && <div className="brundo"><span className="small">Removed {removed.k.name}</span><button className="btn small" onClick={() => act.knowUndo()}>Undo</button></div>}
        {!loaded ? <Skel h={120} r={12} />
          : list.length === 0 ? <Empty icon="file" title="No knowledge yet" text="Upload case studies, decks or product docs, or add a Drive folder. Every agent can quote them, with a link." />
          : <div className="knlist">{list.map((k) => {
            const busy = k.readyAt > Date.now();
            return (
              <div key={k.id} className="knrow">
                {k.via === "gdrive" ? <ToolLogo name="Google Drive" size={28} /> : k.via === "onedrive" ? <ToolLogo name="OneDrive" size={28} /> : <span className="knext">{k.ext.toUpperCase()}</span>}
                <div className="col grow" style={{ gap: 2, minWidth: 0 }}>
                  <span className="knname" title={k.url ?? k.name}>{k.name}</span>
                  <span className="tiny dim">{k.via === "upload" ? size(k.size) : `${k.files} file${k.files === 1 ? "" : "s"}`} · added by {k.addedBy} · {when(k.at)}</span>
                </div>
                <select className="input knkind" value={k.kind} onChange={(e) => act.knowKind(k.id, e.target.value as KnowKind)} aria-label="What it is">{KNOW_KINDS.map(([v, l]) => <option key={v} value={v}>{l}</option>)}</select>
                <span className="knstat">{busy ? <Status tone="mute">{k.via === "upload" ? "Reading…" : "Connecting…"}</Status> : <span title={k.facts.join("\n")}><Status tone="good">{k.via === "upload" ? "Read" : `Connected · ${k.files} files`}</Status><span className="tiny dim"> · used by every agent</span></span>}</span>
                <button className="btn ghost small" title="Remove" aria-label={`Remove ${k.name}`} onClick={() => act.knowRemove(k.id)}><Icon name="x" size={12} /></button>
              </div>);
          })}</div>}
      </div>
    </Section>
  );
}
