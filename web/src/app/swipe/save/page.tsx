"use client";
// The Chrome extension's hand-off. App state lives in the browser, so the extension opens
// /swipe/save?url=…&title=…&image=…&text=…&folder=…&note=…&tags=…&close=1. Any site could craft this link, so
// nothing is stored until the person presses Save: every param is validated (http(s) only, length caps, secret-looking
// params dropped), shown as plain text, and the only navigation is to fixed in-app paths.
import Link from "next/link";
import { Suspense, useEffect, useMemo, useState } from "react";
import { useSearchParams } from "next/navigation";
import { Shell } from "@/components/shell";
import { Icon } from "@/components/icons";
import { Empty, PageHeader, Skel } from "@/components/ui";
import { cleanInput, domainOf, guessType, swipe, typeLabel, useSwipe, type SwipeItem } from "@/lib/swipe";

export default function SaveFromExtension() { return <Shell><Suspense><Save /></Suspense></Shell>; }

function Save() {
  const q = useSearchParams(); const s = useSwipe();
  const close = q.get("close") === "1";
  const input = useMemo(() => cleanInput({ url: q.get("url"), title: q.get("title"), type: q.get("type"), image: q.get("image"), text: q.get("text"), note: q.get("note"), tags: q.get("tags"), folder: q.get("folder") }), [q]);
  const [saved, setSaved] = useState<{ item: SwipeItem; folder: string; folderId: string } | null>(null);
  const [undone, setUndone] = useState(false); const [left, setLeft] = useState(4); const [cancelled, setCancelled] = useState(false);
  // The folder can be changed here before saving; it starts on the one the extension sent.
  const [pickFolder, setPickFolder] = useState<string | null>(null);

  useEffect(() => {  // close=1: after a save, the tab closes itself after a short pause, unless Undo was pressed
    if (!saved || !close || undone) return;
    if (left <= 0) { window.close(); return; }
    const t = setTimeout(() => setLeft(left - 1), 1000); return () => clearTimeout(t);
  }, [saved, close, undone, left]);

  if (!q.get("url")) return <Empty icon="bookmark" title="Nothing to save" text="Open this from the Chrome extension, or save a link from Swipe files." action={<Link className="btn" href="/swipe">Open Swipe files</Link>} />;
  if (!input.ok) return <Empty icon="info" title="Can't save this" text={input.why} action={<Link className="btn" href="/swipe">Open Swipe files</Link>} />;
  if (!s.loaded) return <div style={{ maxWidth: 560 }}><PageHeader title="Save to swipe file" /><Skel h={64} r={12} /></div>;
  if (cancelled) return <Empty icon="x" title="Not saved" text="Nothing was added to your swipe files." action={<Link className="btn" href="/swipe">Open Swipe files</Link>} />;

  const v = { ...input.v, folder: pickFolder ?? input.v.folder };
  const known = s.folders.find((f) => f.name.toLowerCase() === v.folder.toLowerCase());
  const type = v.type ?? guessType(v.url, v.image, v.text);

  if (!saved) return (
    <div style={{ maxWidth: 560 }}>
      <PageHeader title={`Save this to ${v.folder}?`} sub={known ? "From the Chrome extension" : `From the Chrome extension · makes a new folder “${v.folder}”`} />
      <Preview v={{ ...v, type }} />
      <div className="row" style={{ gap: 8, marginTop: 16 }}>
        <select className="input" aria-label="Folder" style={{ width: "auto" }} value={known?.name ?? v.folder} onChange={(e) => setPickFolder(e.target.value)}>
          {!known && <option value={v.folder}>New folder: {v.folder}</option>}
          {s.folders.map((f) => <option key={f.id} value={f.name}>{f.name}</option>)}
        </select>
        <button className="btn primary" autoFocus onClick={() => { const r = swipe.save({ ...v, type, source: "extension" }); setSaved({ item: r.item, folder: r.folder.name, folderId: r.folder.id }); }}>Save to {v.folder}</button>
        <button className="btn ghost" onClick={() => { setCancelled(true); if (close) setTimeout(() => window.close(), 800); }}>Cancel</button>
      </div>
    </div>
  );
  return (
    <div style={{ maxWidth: 560 }}>
      <PageHeader title={undone ? "Not saved" : `Saved to ${saved.folder}`} sub={undone ? "Removed again" : close ? `This tab closes in ${left}s` : undefined} />
      <Preview v={{ ...v, type }} />
      <div className="row" style={{ gap: 8, marginTop: 16 }}>
        {undone ? <button className="btn" onClick={() => { swipe.restore(saved.item); setUndone(false); setLeft(4); }}>Save it again</button>
          : <button className="btn" onClick={() => { swipe.remove(saved.item.id); setUndone(true); }}>Undo</button>}
        <Link className="btn primary" href={`/swipe?folder=${encodeURIComponent(saved.folderId)}`}>Open {saved.folder}</Link>
      </div>
    </div>
  );
}

/** What will be saved, as plain text (never HTML), with the source link opening in a new tab without a referrer. */
function Preview({ v }: { v: { url: string; title: string; type: SwipeItem["type"]; image?: string; text?: string; note?: string; tags: string[] } }) {
  return (
    <div className="formbox col swsavecard">
      <div className="swsaved">
        <span className="swthumb">{v.image ? <img src={v.image} alt="" referrerPolicy="no-referrer" width={36} height={36} style={{ objectFit: "cover", borderRadius: 8 }} /> : <Icon name="bookmark" size={16} />}</span>
        <div className="col grow" style={{ gap: 2, minWidth: 0 }}><b className="small swtitle1">{v.title}</b>
          <a className="tiny swlink" href={v.url} target="_blank" rel="noopener noreferrer">{domainOf(v.url)} · {typeLabel(v.type)}<Icon name="out" size={10} /></a></div>
      </div>
      {v.text && <p className="small swquote">{v.text.length > 400 ? `${v.text.slice(0, 400)}…` : v.text}</p>}
      {(v.note || v.tags.length > 0) && <span className="tiny dim">{[v.note, v.tags.length ? v.tags.join(", ") : ""].filter(Boolean).join(" · ")}</span>}
    </div>
  );
}
