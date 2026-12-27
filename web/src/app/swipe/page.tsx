"use client";
// Swipe files, workspace level: a left rail (everything, what it's for, boards), filters on top, a wall of pictures at
// their own shape, and a full-screen view per item with auto-tags, the one-line read and one next step. Pictures come
// from the Chrome extension or a paste; imports from X bookmarks and Instagram's export.
import { Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useRouter, useSearchParams } from "next/navigation";
import { Modal, Shell } from "@/components/shell";
import { Icon } from "@/components/icons";
import { Favicon } from "@/components/datatable";
import { ChromeLogo } from "@/components/tool-logo";
import { Empty, PageHeader, Skel } from "@/components/ui";
import { act, useStore } from "@/lib/store";
import { gtm, useGtm } from "@/lib/gtm";
import { ANALYSE, analysesLeft, domainOf, groupOf, GROUPS, guessType, platformOf, savedAgo, swipe, TYPES, typeIcon, typeLabel, useSwipe, whyItWorks, type Analysis, type SwipeGroup, type SwipeItem, type SwipeType } from "@/lib/swipe";
import { demoXBookmarks, readInstagramExport } from "@/lib/swipe-import";
import { charge, useCredits } from "@/components/credits";
import { InspirationView } from "@/components/pr-inspiration";
import Link from "next/link";

export default function SwipePage() { return <Shell><Suspense><Body /></Suspense></Shell>; }

const PLATFORMS = ["LinkedIn", "Meta", "Google", "X", "YouTube", "TikTok", "Reddit", "Email", "Web"];
const shotSrc = (i: SwipeItem) => i.shot ? `/api/swipe/file?k=${encodeURIComponent(i.shot)}` : i.image && /^https?:\/\//.test(i.image) ? i.image : "";
const pasted = (i: SwipeItem) => typeof window !== "undefined" && i.source === "app" && i.url.startsWith(`${window.location.origin}/swipe`);
const where = (i: SwipeItem) => (pasted(i) ? "Pasted" : domainOf(i.url));
/** Tags shown on a card: the patterns first, the platform last (the favicon already says where it's from). */
const shownTags = (i: SwipeItem) => i.tags.filter((t) => !PLATFORMS.includes(t));

function Body() {
  const s = useSwipe(); const router = useRouter(); const q = useSearchParams();
  const review = !!useCredits()?.review;  // the store reviewer: no imports (they use paid server calls)
  const tab = q.get("tab") === "extension" ? "extension" : q.get("tab") === "pr" ? "pr" : "files";
  const group = (GROUPS.some((g) => g.id === q.get("group")) ? q.get("group") : "all") as SwipeGroup | "all";
  const folder = q.get("folder") ?? "all";
  const nav = (g: string, f = "all") => { setAnalysis(null); const p = new URLSearchParams(); if (g !== "all") p.set("group", g); if (f !== "all") p.set("folder", f); router.replace(p.size ? `/swipe?${p}` : "/swipe"); };
  const [text, setText] = useState(""); const [type, setType] = useState<SwipeType | "all">("all");
  const [platform, setPlatform] = useState("all"); const [tag, setTag] = useState("all");
  const [open, setOpen] = useState<string | null>(null); const [removed, setRemoved] = useState<SwipeItem | null>(null);
  const [analysis, setAnalysis] = useState<Analysis | "cap" | null>(null);
  const [modal, setModal] = useState<"" | "link" | "x" | "instagram">(q.get("import") === "x" ? "x" : q.get("import") === "instagram" ? "instagram" : "");
  const [drop, setDrop] = useState(false); const [uploading, setUploading] = useState(0);

  const f = s.folders.find((x) => x.id === folder);
  const upload = useCallback(async (files: File[]) => {
    const imgs = files.filter((x) => /^image\/(png|jpeg|webp)$/.test(x.type)).slice(0, 10);
    if (!imgs.length) { act.notify("Paste or drop a PNG, JPEG or WebP picture"); return; }
    setUploading((n) => n + imgs.length);
    let ok = 0;
    for (const file of imgs) {
      try {
        const pic = await shrink(file);
        const body = new FormData();
        body.set("meta", JSON.stringify({ url: `${window.location.origin}/swipe?pasted=${Date.now()}${ok}`, title: file.name && !/^image\.\w+$/.test(file.name) ? file.name.replace(/\.\w+$/, "") : "Pasted picture", type: "image", folder: f?.id ?? "", w: pic.w, h: pic.h, source: "app" }));
        body.set("shot", pic.blob, "shot.jpg");
        const r = await fetch("/api/swipe/save", { method: "POST", body });
        if (r.ok) ok++; else act.notify((await r.json().catch(() => ({}))).error ?? "Couldn't save that picture");
      } catch { act.notify("Couldn't read that picture"); }
      setUploading((n) => n - 1);
    }
    if (ok) { await swipe.pull(); act.notify(`Saved ${ok} picture${ok === 1 ? "" : "s"}`); }
  }, [f?.id]);

  // Paste a screenshot anywhere on the page (not while typing in a field).
  useEffect(() => {
    const onPaste = (e: ClipboardEvent) => {
      const t = e.target as HTMLElement | null; if (t?.closest("input, textarea, [contenteditable]")) return;
      const files = [...(e.clipboardData?.files ?? [])]; if (files.length) { e.preventDefault(); void upload(files); }
    };
    window.addEventListener("paste", onPaste); return () => window.removeEventListener("paste", onPaste);
  }, [upload]);

  const inGroup = s.items.filter((i) => group === "all" || groupOf(i, s.folders) === group);
  const inFolder = s.items.filter((i) => folder === "all" ? inGroup.includes(i) : i.folder === folder || !!i.also?.includes(folder));
  const allTags = useMemo(() => [...new Set(inFolder.flatMap(shownTags))].sort(), [inFolder]);
  const shown = inFolder.filter((i) => (type === "all" || i.type === type) && (platform === "all" || platformOf(i.url) === platform || (pasted(i) && platform === "Web"))
    && (tag === "all" || i.tags.includes(tag))
    && (!text || `${i.title} ${i.text ?? ""} ${i.note ?? ""} ${i.tags.join(" ")} ${i.url}`.toLowerCase().includes(text.toLowerCase())));
  const filtered = type !== "all" || platform !== "all" || tag !== "all" || !!text;
  const at = shown.findIndex((i) => i.id === open);
  const item = at >= 0 ? shown[at] : s.items.find((i) => i.id === open);
  const g = GROUPS.find((x) => x.id === group);
  const scope = f ? f.name : g ? g.label : "All saves";

  if (tab === "extension") return <Extension />;
  // PR examples are kept in the same saved place.
  if (tab === "pr") return <div className="swl"><Rail group="pr" folder="all" nav={nav} /><div className="swmain"><InspirationView title="PR examples" /></div></div>;
  return (
    <div onDragOver={(e) => { if (e.dataTransfer.types.includes("Files")) { e.preventDefault(); setDrop(true); } }} onDragLeave={(e) => { if (e.currentTarget === e.target) setDrop(false); }}
      onDrop={(e) => { e.preventDefault(); setDrop(false); void upload([...e.dataTransfer.files]); }} className={drop ? "swdropping" : ""}>
      <PageHeader title="Swipe files" sub={s.loaded ? `${s.items.length} saved` : "Loading…"}
        actions={<><ImportMenu onPick={setModal} review={review} onChrome={() => STORE_URL ? window.open(STORE_URL, "_blank", "noopener") : router.push("/swipe?tab=extension")} /><button className="btn primary" onClick={() => setModal("link")}><Icon name="plus" size={14} />Save a link</button></>} />

      <div className="swl">
        <Rail group={group} folder={folder} nav={nav} />
        <div className="swmain">
          <div className="swbar">
            <div className="swsearch"><Icon name="search" size={14} /><input aria-label="Search saved items" placeholder={`Search ${scope}`} value={text} onChange={(e) => setText(e.target.value)} /></div>
            <select className="input swsel" value={type} onChange={(e) => setType(e.target.value as SwipeType | "all")} aria-label="Type"><option value="all">Any type</option>{TYPES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}</select>
            <select className="input swsel" value={platform} onChange={(e) => setPlatform(e.target.value)} aria-label="Platform"><option value="all">Any platform</option>{PLATFORMS.map((p) => <option key={p} value={p}>{p}</option>)}</select>
            <select className="input swsel" value={tag} onChange={(e) => setTag(e.target.value)} aria-label="Tag" disabled={!allTags.length}><option value="all">Any tag</option>{allTags.map((t) => <option key={t} value={t}>{t}</option>)}</select>
            {filtered && <button className="btn ghost small" onClick={() => { setText(""); setType("all"); setPlatform("all"); setTag("all"); }}>Clear</button>}
            <span className="grow" />
            {shown.length > 1 && analysis !== "cap" && <button className="btn small" title={`One line on the pattern, then 3 things to copy · ${analysesLeft(s)} of ${ANALYSE.perDay} left today`} disabled={analysesLeft(s) <= 0}
              onClick={() => setAnalysis(swipe.analyse(`${group}/${folder}`, shown) ?? "cap")}><Icon name="sparkles" size={13} />Find patterns</button>}
          </div>

          {analysis && <div className="swanalyse">
            {analysis === "cap" ? <span className="small dim grow">You&apos;ve used today&apos;s {ANALYSE.perDay} analyses. More tomorrow.</span>
              : <div className="grow" style={{ minWidth: 0 }}><div className="small"><Icon name="sparkles" size={13} /> <b>{analysis.line}</b></div><ul className="small dim">{analysis.points.map((p) => <li key={p}>{p}</li>)}</ul></div>}
            <button className="btn ghost small" onClick={() => setAnalysis(null)} aria-label="Close"><Icon name="x" size={13} /></button>
          </div>}
          {removed && <div className="swundo"><span className="small">Removed “{removed.title}”</span><button className="btn small" onClick={() => { swipe.restore(removed); setRemoved(null); }}>Undo</button></div>}
          {s.trash && <div className="swundo"><span className="small">Deleted board “{s.trash.folder.name}” and its {s.trash.items.length} saved</span><button className="btn small" onClick={() => swipe.undoDelete()}>Undo</button></div>}
          {uploading > 0 && <div className="swundo"><span className="small row" style={{ gap: 8 }}><span className="spin" />Saving {uploading} picture{uploading === 1 ? "" : "s"}…</span></div>}

          {!s.loaded ? <div className="swmason">{[180, 260, 140, 220, 300, 160, 240, 200].map((h, n) => <div key={n} className="swm"><Skel h={h} r={10} /><div style={{ padding: 10 }}><Skel w="80%" /><Skel w="50%" h={10} /></div></div>)}</div>
            : inFolder.length === 0 ? <Empty icon="bookmark" title={f ? `Nothing on ${f.name} yet` : g ? `No ${g.label.toLowerCase()} saved yet` : "Nothing saved yet"}
                text={review ? "Click the extension's icon on any ad, post or page to save it here." : "Click the Chrome extension on any ad, post or page, paste a screenshot here, or import your X bookmarks."}
                action={<div className="row" style={{ gap: 8, justifyContent: "center" }}>{STORE_URL && !review && <a className="btn primary" href={STORE_URL} target="_blank" rel="noopener noreferrer"><ChromeLogo size={14} />Add to Chrome</a>}<button className="btn" onClick={() => setModal("link")}>Save a link</button>{!review && <button className="btn ghost" onClick={() => setModal("x")}>Import X bookmarks</button>}</div>} />
            : shown.length === 0 ? <Empty icon="search" title="Nothing matches" text="Try another word or filter." action={<button className="btn" onClick={() => { setText(""); setType("all"); setPlatform("all"); setTag("all"); }}>Clear filters</button>} />
            : <div className="swmason">{shown.map((i) => <Card key={i.id} i={i} onOpen={() => setOpen(i.id)} onTag={setTag} />)}</div>}
          {s.loaded && <p className="tiny dim swhint"><Icon name="image" size={12} /> Paste a screenshot (⌘V) or drop pictures anywhere here to save them{f ? ` to ${f.name}` : ""}.</p>}
        </div>
      </div>

      {item && <Lightbox i={item} pos={at >= 0 ? { n: at + 1, of: shown.length } : null} onClose={() => setOpen(null)}
        onStep={(d) => { const n = shown[at + d]; if (n) setOpen(n.id); }}
        onRemove={() => { setRemoved(item); swipe.remove(item.id); setOpen(null); }} />}
      {modal === "link" && <AddLink defaultFolder={f?.id ?? ""} onClose={() => setModal("")} />}
      {modal === "x" && <XImport onClose={() => { setModal(""); if (q.get("import")) router.replace("/swipe"); }} result={q.get("result")} onDone={(id) => nav("all", id)} />}
      {modal === "instagram" && <IgImport onClose={() => { setModal(""); if (q.get("import")) router.replace("/swipe"); }} onDone={() => nav("ads")} />}
    </div>
  );
}

/** A pasted picture, made smaller in the browser: at most 1600 px wide, JPEG. */
async function shrink(file: File): Promise<{ blob: Blob; w: number; h: number }> {
  const bmp = await createImageBitmap(file);
  const k = Math.min(1, 1600 / bmp.width); const w = Math.round(bmp.width * k), h = Math.round(bmp.height * k);
  const c = document.createElement("canvas"); c.width = w; c.height = h; c.getContext("2d")!.drawImage(bmp, 0, 0, w, h);
  const blob = await new Promise<Blob>((res, rej) => c.toBlob((b) => (b ? res(b) : rej(new Error("no picture"))), "image/jpeg", 0.86));
  return { blob, w, h };
}

/** Every board dropdown ends with "+ New board…", which turns into a name box right there. */
function BoardSelect({ value, onChange }: { value: string; onChange: (id: string) => void }) {
  const s = useSwipe(); const [name, setName] = useState<string | null>(null);
  if (name !== null) return (
    <form className="row" style={{ gap: 6 }} onSubmit={(e) => { e.preventDefault(); if (name.trim()) onChange(swipe.addFolder(name)); setName(null); }}>
      <input aria-label="New board name" className="input grow" autoFocus placeholder="New board name" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Escape") setName(null); }} />
      <button className="btn small primary" type="submit" disabled={!name.trim()}>Add</button>
      <button className="btn small ghost" type="button" onClick={() => setName(null)}>Cancel</button>
    </form>);
  return (
    <select aria-label="Board" className="input" value={value} onChange={(e) => (e.target.value === "__new" ? setName("") : onChange(e.target.value))}>
      <option value="">No board</option>{s.folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}<option value="__new">+ New board…</option>
    </select>);
}

/** The left rail: everything, then what it's for (the agent it feeds), then boards. */
function Rail({ group, folder, nav }: { group: SwipeGroup | "all" | "pr"; folder: string; nav: (g: string, f?: string) => void }) {
  const s = useSwipe(); const [name, setName] = useState<string | null>(null); const [edit, setEdit] = useState<{ id: string; name: string } | null>(null);
  const count = (id: string) => s.items.filter((i) => i.folder === id || !!i.also?.includes(id)).length;
  return (
    <nav className="swfolders" aria-label="Swipe files">
      <button className={group === "all" && folder === "all" ? "on" : ""} onClick={() => nav("all")}><Icon name="grid" size={14} /><span className="grow">All saves</span><span className="dim">{s.items.length}</span></button>
      <div className="swfhead">What it&apos;s for</div>
      {GROUPS.map((x) => <button key={x.id} className={group === x.id && folder === "all" ? "on" : ""} onClick={() => nav(x.id)} title={`${x.hint} · used by ${x.agent}`}>
        <Icon name={x.icon} size={14} /><span className="grow">{x.label}</span><span className="dim">{s.items.filter((i) => groupOf(i, s.folders) === x.id).length}</span></button>)}
      <Link className={`swflink ${group === "pr" ? "on" : ""}`} href="/swipe?tab=pr" title="Great pitches, press releases and newsrooms, with why they work · used by PR & Media"><Icon name="sparkles" size={14} /><span className="grow">PR examples</span></Link>
      <div className="swfhead">Find more</div>
      <Link className="swflink" href="/creatives/ad-library" title="Real B2B ads; Save sends one here"><Icon name="image" size={14} /><span className="grow">Ad library</span><Icon name="chevron" size={12} /></Link>
      <Link className="swflink" href="/social/viral" title="Top LinkedIn posts in your topics; Save sends one here"><Icon name="flame" size={14} /><span className="grow">Viral posts</span><Icon name="chevron" size={12} /></Link>
      <div className="swfhead spread"><span>Boards</span><button type="button" className="swfplus" title="New board" aria-label="New board" onClick={() => setName("")}><Icon name="plus" size={13} /></button></div>
      {s.folders.map((fo) => edit?.id === fo.id
        ? <form key={fo.id} className="swfedit" onSubmit={(e) => { e.preventDefault(); swipe.renameFolder(fo.id, edit.name); setEdit(null); }}><input aria-label="Board name" className="input" autoFocus value={edit.name} onChange={(e) => setEdit({ id: fo.id, name: e.target.value })} onBlur={() => { swipe.renameFolder(fo.id, edit.name); setEdit(null); }} /></form>
        : <div key={fo.id} className={`swf ${folder === fo.id ? "on" : ""}`}>
            <button className="swfmain" onClick={() => nav("all", fo.id)}><Icon name="folder" size={14} /><span className="grow">{fo.name}</span><span className="dim">{count(fo.id)}</span></button>
            <span className="swfacts"><button title="Rename" onClick={() => setEdit({ id: fo.id, name: fo.name })}><Icon name="pen" size={12} /></button><button title="Delete board (you can undo)" onClick={() => { swipe.deleteFolder(fo.id); if (folder === fo.id) nav("all"); }}><Icon name="x" size={12} /></button></span>
          </div>)}
      {name === null ? <button className="swnew" onClick={() => setName("")}><Icon name="plus" size={14} />New board</button>
        : <form className="swfedit" onSubmit={(e) => { e.preventDefault(); if (name.trim()) nav("all", swipe.addFolder(name)); setName(null); }}><input aria-label="Board name" className="input" autoFocus placeholder="Board name" value={name} onChange={(e) => setName(e.target.value)} onBlur={() => { if (!name.trim()) setName(null); }} /></form>}
    </nav>
  );
}

/** One saved thing on the wall: the real picture at its own shape, or a drawn card when there's no picture. */
function Card({ i, onOpen, onTag }: { i: SwipeItem; onOpen: () => void; onTag: (t: string) => void }) {
  const src = shotSrc(i); const tags = shownTags(i);
  const ratio = i.shotW && i.shotH ? Math.max(0.5, Math.min(2.2, i.shotW / i.shotH)) : undefined;
  return (
    <div className="swm">
      <button className="swmhit" onClick={onOpen} title={i.note || i.title} aria-label={`Open ${i.title}`}>
        {src ? <span className="swmimg" style={ratio ? { aspectRatio: String(ratio) } : undefined}>{/* eslint-disable-next-line @next/next/no-img-element */}<img src={src} alt="" loading="lazy" referrerPolicy="no-referrer" /></span>
          : <TextCard i={i} />}
        <span className="swmbody">
          <span className="swmsrc"><Favicon domain={domainOf(i.url)} size={14} /><span className="grow">{where(i)}</span><span className="dim">{savedAgo(i.at)}</span></span>
          {(src || i.type === "video") && <span className="swtitle">{i.video && <Icon name="play" size={11} />} {i.title}</span>}
        </span>
      </button>
      {tags.length > 0 && <span className="swtags">{tags.slice(0, 3).map((t) => <button key={t} onClick={() => onTag(t)} title={`Show everything tagged ${t}`}>{t}</button>)}</span>}
    </div>
  );
}

/** No picture yet (links, X bookmarks, demo): the text, laid out like the thing it is. */
function TextCard({ i }: { i: SwipeItem }) {
  const d = domainOf(i.url);
  // The title shows once, here (the card's footer has only the source); the text follows when it says more.
  const raw = i.text ?? ""; const t0 = i.title.replace(/[.…]+$/, "");
  const rest = raw.startsWith(t0) ? raw.slice(t0.length).replace(/^[\s.:,…-]+/, "") : raw;
  if (i.type === "page") return <span className="swtc page"><span className="swbrowser"><i /><i /><i /><span>{d}</span></span><b>{i.title}</b>{(rest || i.note) && <span className="dim">{rest || i.note}</span>}</span>;
  if (i.type === "video") return <span className="swtc video"><Icon name="play" size={22} /></span>;
  if (i.type === "email") return <span className="swtc email"><span className="swtch"><Icon name="mail" size={12} />Email</span><b>{i.title}</b>{rest && <span>{rest}</span>}</span>;
  const lead = i.type === "ad" ? i.title : "";
  return (
    <span className={`swtc t-${i.type}`}>
      <span className="swtch"><Favicon domain={d} size={14} /><span>{i.type === "ad" ? "Sponsored" : typeLabel(i.type)}</span></span>
      {lead && <b>{lead}</b>}
      <span className="swtcx">{lead ? rest || raw : raw.startsWith(t0) ? raw : [i.title, raw].filter(Boolean).join("\n\n")}</span>
    </span>
  );
}

/** Full-screen view: the picture large on the left; details, tags, the read and next steps on the right. */
function Lightbox({ i, pos, onClose, onStep, onRemove }: { i: SwipeItem; pos: { n: number; of: number } | null; onClose: () => void; onStep: (d: number) => void; onRemove: () => void }) {
  const s = useSwipe(); useGtm(); useStore(); const router = useRouter();
  const [note, setNote] = useState(i.note ?? ""); const [adding, setAdding] = useState<string | null>(null);
  useEffect(() => { setNote(i.note ?? ""); setAdding(null); }, [i.id]);  // eslint-disable-line react-hooks/exhaustive-deps
  const [el, setEl] = useState<HTMLElement | null>(null); useEffect(() => { setEl(document.body); }, []);
  const panel = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement)?.closest("input, textarea, select")) return;
      if (e.key === "Escape") onClose(); else if (e.key === "ArrowRight") onStep(1); else if (e.key === "ArrowLeft") onStep(-1);
    };
    addEventListener("keydown", k); return () => removeEventListener("keydown", k);
  }, [onClose, onStep]);

  const src = shotSrc(i); const g = groupOf(i, s.folders);
  const setTags = (tags: string[]) => swipe.edit(i.id, { tags: [...new Set(tags.map((t) => t.trim()).filter(Boolean))].slice(0, 10) });
  const remix = () => { const id = gtm.startFrom({ title: i.title, from: `Swipe file: ${where(i)}`, angle: "remix", pillar: shownTags(i)[0] ?? "idea" }, "text", "profile"); router.push(`/social/write?id=${id}`); };
  const brief = () => { const k = i.title.toLowerCase().replace(/[^a-z0-9\s-]/g, " ").replace(/\s+/g, " ").trim().split(" ").slice(0, 6).join(" "); act.addOwn(k, { plan: false }); act.notify(`Added “${k}” to your ideas`, "/board"); onClose(); };
  // One recommended next step, by what it is and what it's for; the rest are plain links.
  const uses: { id: SwipeGroup; label: string; icon: string; title: string; run: () => void }[] = [
    { id: "social", label: i.type === "thread" || i.type === "post" ? "Write a LinkedIn post like this" : "Turn it into a LinkedIn post", icon: "at", title: "Your Claude writes a post in your voice, inspired by this (never copied)", run: remix },
    { id: "ads", label: i.type === "ad" || i.type === "image" ? "Make ads like this" : "Make ads from this idea", icon: "image", title: "Opens a new creative set with this as the idea", run: () => router.push(`/creatives/sets?idea=${encodeURIComponent(i.title)}`) },
    { id: "pages", label: i.type === "page" ? "Brief a page like this" : "Brief a page on this", icon: "search", title: "Adds it to Search's ideas on the Board", run: brief },
    { id: "emails", label: "Use it in the next issue", icon: "mail", title: "Opens the Newsletter with this as an idea", run: () => router.push("/newsletter") },
    { id: "outbound", label: "Write first lines like this", icon: "send", title: "Opens Outbound's builder; tell the Assistant to write first lines like this", run: () => router.push("/outbound/find") },
  ];
  const ranked = [...uses.filter((u) => u.id === g), ...uses.filter((u) => u.id !== g && ["social", "ads", "pages"].includes(u.id))];
  // A saved video: edit their own talking-head clip with its recipe ("Make it like this").
  const likeThis = i.type === "video" && !pasted(i) && /^https?:/.test(i.url)
    ? { id: "ads" as SwipeGroup, label: "Edit my video like this", icon: "video", title: "Copies its pace, captions, zooms and graphics onto your own clip (never its footage, words or music)", run: () => router.push(`/creatives/video?ref=${encodeURIComponent(i.url)}`) } : null;
  const [main, ...rest] = likeThis ? [likeThis, ...ranked.slice(0, 2)] : ranked;
  const why = i.why || whyItWorks(i);
  if (!el) return null;
  return createPortal(
    <div className="swlb" role="dialog" aria-modal="true" aria-label={i.title}>
      <div className="swlbstage" onClick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
        {i.video && !src ? <video src={`/api/swipe/file?k=${encodeURIComponent(i.video)}`} controls playsInline preload="metadata" style={{ width: "100%", borderRadius: 8, background: "#000" }} />
          : src ? <>{/* eslint-disable-next-line @next/next/no-img-element */}<img src={src} alt={i.title} referrerPolicy="no-referrer" />
            {i.video && <div style={{ marginTop: 12 }}><span className="tiny" style={{ color: "#fff", opacity: .8 }}>The ad&apos;s video</span><video src={`/api/swipe/file?k=${encodeURIComponent(i.video)}`} controls playsInline preload="metadata" style={{ display: "block", width: "100%", maxHeight: "70vh", marginTop: 6, borderRadius: 8, background: "#000" }} /></div>}</>
          : <div className="swlbtext"><TextCard i={i} />{i.text && <p>{i.text}</p>}</div>}
        {pos && pos.n > 1 && <button className="swlbnav prev" onClick={() => onStep(-1)} aria-label="Previous"><Icon name="chevron" size={18} /></button>}
        {pos && pos.n < pos.of && <button className="swlbnav next" onClick={() => onStep(1)} aria-label="Next"><Icon name="chevron" size={18} /></button>}
      </div>
      <aside className="swlbside" ref={panel}>
        <div className="spread"><span className="tiny dim row" style={{ gap: 6 }}><Icon name={typeIcon(i.type)} size={12} />{typeLabel(i.type)} · {platformOf(i.url) === "Web" ? where(i) : platformOf(i.url)}{pos ? ` · ${pos.n} of ${pos.of}` : ""}</span>
          <button className="btn ghost small" onClick={onClose} aria-label="Close"><Icon name="x" size={14} /></button></div>
        <h2 className="swdtitle">{i.title}</h2>
        {!pasted(i) && <a className="small swlink" href={i.url} target="_blank" rel="noopener noreferrer" title="Open the original in a new tab"><Favicon domain={domainOf(i.url)} size={14} />{domainOf(i.url)}<Icon name="out" size={12} /></a>}
        <span className="tiny dim">Saved {savedAgo(i.at)} by {i.by}{i.source === "extension" ? " with the extension" : i.source === "x" ? " from X bookmarks" : i.source === "instagram" ? " from Instagram" : ""}</span>

        <div className="swlbtags">
          {shownTags(i).map((t) => <span key={t} className="swchip">{t}<button onClick={() => setTags(i.tags.filter((x) => x !== t))} aria-label={`Remove ${t}`}><Icon name="x" size={10} /></button></span>)}
          {adding === null ? <button className="swchip add" onClick={() => setAdding("")}><Icon name="plus" size={11} />Tag</button>
            : <form onSubmit={(e) => { e.preventDefault(); if (adding.trim()) setTags([...i.tags, adding.slice(0, 40)]); setAdding(null); }}><input className="input swtagin" autoFocus value={adding} placeholder="Tag" onChange={(e) => setAdding(e.target.value)} onBlur={() => { if (adding.trim()) setTags([...i.tags, adding.slice(0, 40)]); setAdding(null); }} /></form>}
          {i.auto && <span className="tiny dim" title="Tags were picked automatically when you saved it. Remove or add any.">Auto-tagged</span>}
        </div>

        {why && <div className="swwhy"><Icon name="sparkles" size={13} /><span><b>Why it works:</b> {why}</span></div>}
        {i.text && src && <p className="small swquote">{i.text}</p>}

        <div className="col" style={{ gap: 8 }}>
          {main && <button className="btn primary swmainbtn" onClick={main.run} title={main.title}><Icon name={main.icon} size={14} />{main.label}</button>}
          <div className="swalt">{rest.map((u) => <button key={u.id} className="linklike" onClick={u.run} title={u.title}>{u.label}</button>)}</div>
        </div>

        <label className="swfield"><span className="tiny dim">Board</span>
          <BoardSelect value={i.folder} onChange={(v) => swipe.move(i.id, v)} /></label>
        {i.folder && <div className="swfield"><span className="tiny dim">Also in</span>
          <div className="row wrap" style={{ gap: 6 }}>
            {(i.also ?? []).map((id) => { const f = s.folders.find((x) => x.id === id); return f ? <span key={id} className="chip">{f.name}<button type="button" className="linkbtn" aria-label={`Take off ${f.name}`} onClick={() => swipe.alsoIn(i.id, id, false)}><Icon name="x" size={10} /></button></span> : null; })}
            {s.folders.some((f) => f.id !== i.folder && !i.also?.includes(f.id)) && <select aria-label="Add to another board" className="input" value="" onChange={(e) => e.target.value && swipe.alsoIn(i.id, e.target.value, true)} style={{ width: 180 }}>
              <option value="">+ Another board</option>{s.folders.filter((f) => f.id !== i.folder && !i.also?.includes(f.id)).map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}</select>}
          </div></div>}
        <label className="swfield"><span className="tiny dim">Note</span><textarea aria-label="Why you saved it" className="input" rows={3} placeholder="Why you saved it" value={note} onChange={(e) => setNote(e.target.value)} onBlur={() => swipe.edit(i.id, { note: note.trim() })} /></label>
        <button className="btn ghost small danger" style={{ alignSelf: "flex-start" }} onClick={onRemove}>Remove from swipe files</button>
      </aside>
    </div>, el);
}

function ImportMenu({ onPick, onChrome, review }: { onPick: (m: "link" | "x" | "instagram") => void; onChrome: () => void; review?: boolean }) {
  const [open, setOpen] = useState(false); const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", away); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [open]);
  const pick = (m: "link" | "x" | "instagram") => { setOpen(false); onPick(m); };
  return (
    <span className="pop" ref={ref}>
      <button className="btn" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>Add<Icon name="down" size={12} /></button>
      {open && <div className="popmenu swimpmenu" role="menu">
        <button role="menuitem" onClick={() => { setOpen(false); onChrome(); }}><span className="row" style={{ gap: 8 }}><ChromeLogo size={14} />Add to Chrome</span><span className="tiny dim">Save from any site in one click</span></button>
        {!review && <><button role="menuitem" onClick={() => pick("x")}><span className="row" style={{ gap: 8 }}><Icon name="bookmark" size={14} />X bookmarks</span><span className="tiny dim">Every post you bookmarked on X, kept in sync</span></button>
        <button role="menuitem" onClick={() => pick("instagram")}><span className="row" style={{ gap: 8 }}><Icon name="image" size={14} />Instagram saved</span><span className="tiny dim">From Instagram&apos;s own export of your saved posts</span></button>
        </>}
      </div>}
    </span>
  );
}

/** Save a link: goes through the same save as the extension, so it's tagged automatically. */
function AddLink({ defaultFolder, onClose }: { defaultFolder?: string; onClose: () => void }) {
  const s = useSwipe();
  const [url, setUrl] = useState(""); const [folder, setFolder] = useState(defaultFolder ?? "");
  const [note, setNote] = useState(""); const [err, setErr] = useState(""); const [busy, setBusy] = useState(false);
  const save = async () => {
    let u = url.trim(); if (!u || busy) return; if (!/^https?:\/\//.test(u)) u = `https://${u}`;
    try { new URL(u); } catch { setErr("That doesn't look like a link"); return; }
    setBusy(true);
    try {
      const body = new FormData();
      body.set("meta", JSON.stringify({ url: u, title: domainOf(u), type: guessType(u), folder, note: note.trim(), source: "app" }));
      const r = await fetch("/api/swipe/save", { method: "POST", body });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) { setErr(j.error ?? "Couldn't save that link"); setBusy(false); return; }
      await swipe.pull(); act.notify(folder ? `Saved to ${s.folders.find((x) => x.id === folder)?.name ?? "your board"}` : "Saved"); onClose();
    } catch { setErr("Couldn't save that link"); setBusy(false); }
  };
  return (
    <Modal onClose={onClose}>
      <h3 style={{ margin: 0 }}>Save a link</h3>
      <label className="swfield"><span className="tiny dim">Link</span><input aria-label="https://" className="input" autoFocus placeholder="https://…" value={url} onChange={(e) => { setUrl(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && save()} aria-invalid={!!err} /></label>
      {err && <span className="small" role="alert" style={{ color: "var(--bad)" }}>{err}</span>}
      <label className="swfield"><span className="tiny dim">Board</span><BoardSelect value={folder} onChange={setFolder} /></label>
      <label className="swfield"><span className="tiny dim">Note · optional</span><textarea aria-label="Why you saved it" className="input" rows={2} placeholder="Why you saved it" value={note} onChange={(e) => setNote(e.target.value)} /></label>
      <span className="tiny dim">Tags are added for you. For a picture of the page, save it with the Chrome extension.</span>
      <div className="row" style={{ gap: 8 }}><button className="btn primary" disabled={!url.trim() || busy} onClick={save}>{busy ? "Saving…" : "Save link"}</button><button className="btn ghost" onClick={onClose}>Cancel</button></div>
    </Modal>
  );
}

type XRow = { id: string; text: string; url: string; author: string; handle: string; at: string };
const toRows = (b: XRow[]) => b.map((x) => ({ extId: `x:${x.id}`, url: x.url, title: x.text.split("\n")[0]!.slice(0, 120) || `@${x.handle}`, text: x.text, type: "thread" as const, by: x.author ? `${x.author} (@${x.handle})` : `@${x.handle}`, at: Date.parse(x.at) || undefined, source: "x" as const }));

/** X bookmarks: the official API when the server has X keys; otherwise the demo, clearly labeled. */
function XImport({ onClose, onDone, result }: { onClose: () => void; onDone: (folderId: string) => void; result: string | null }) {
  const s = useSwipe();
  const [st, setSt] = useState<{ configured: boolean; connected: boolean; handle?: string } | null>(null);
  const [phase, setPhase] = useState<"idle" | "importing" | "done" | "error">("idle"); const [msg, setMsg] = useState("");
  const x = s.imports?.x;
  useEffect(() => { fetch("/api/imports/x/status", { cache: "no-store" }).then((r) => r.json()).then(setSt).catch(() => setSt({ configured: false, connected: false })); }, []);
  const finish = (rows: XRow[], demo: boolean) => {
    const r = swipe.importItems("X bookmarks", "social", toRows(rows));
    swipe.setImports({ x: { syncDaily: x?.syncDaily ?? true, last: Date.now(), count: (x?.count ?? 0) + r.added, demo } });
    setMsg(r.added ? `Imported ${r.added} bookmark${r.added === 1 ? "" : "s"}${r.skipped ? ` · ${r.skipped} already saved` : ""}` : `Nothing new · ${r.skipped} already saved`);
    setPhase("done");
  };
  const run = async () => {
    if (!(await charge("swipe.x_import", { ref: "x" })).ok) return;
    setPhase("importing");
    if (!st?.configured) { await new Promise((r) => setTimeout(r, 1400)); finish(demoXBookmarks(), true); return; }
    try { const r = await fetch("/api/imports/x/sync", { method: "POST" }); const j = await r.json(); if (!r.ok) throw new Error(j.error); finish(j.items ?? [], false); }
    catch { setMsg("Couldn't reach X. Try again in a minute."); setPhase("error"); }
  };
  // Coming back from X's sign-in: import straight away.
  useEffect(() => { if (result === "connected" && st?.connected && phase === "idle") run(); }, [result, st?.connected]);  // eslint-disable-line react-hooks/exhaustive-deps
  const folderId = s.folders.find((f) => f.name === "X bookmarks")?.id;
  const sync = (on: boolean) => { swipe.setImports({ x: { syncDaily: on } }); if (st?.configured) fetch("/api/imports/x/sync", { method: "PATCH", headers: { "content-type": "application/json" }, body: JSON.stringify({ syncDaily: on }) }).catch(() => {}); };
  return (
    <Modal onClose={onClose}>
      <div className="spread"><h3 style={{ margin: 0 }}>Import X bookmarks</h3><button className="btn ghost small" onClick={onClose} aria-label="Close"><Icon name="x" size={14} /></button></div>
      {!st ? <Skel h={60} r={8} /> : <>
        <p className="small dim" style={{ margin: 0 }} title="You allow read-only access to your bookmarks on X; we never post or change anything.">Your X bookmarks, in an “X bookmarks” folder.</p>
        {result === "denied" && <span className="small" style={{ color: "var(--bad)" }}>X sign-in was canceled.</span>}
        {result === "expired" && <span className="small" style={{ color: "var(--bad)" }}>That sign-in link expired. Start again.</span>}
        {result === "failed" && <span className="small" style={{ color: "var(--bad)" }}>X didn&apos;t accept the sign-in. Try again.</span>}
        {phase === "importing" && <div className="row small" style={{ gap: 8 }}><span className="spin" />Importing your bookmarks…</div>}
        {(phase === "done" || phase === "error") && <div className="row small" style={{ gap: 8, color: phase === "error" ? "var(--bad)" : undefined }}><Icon name={phase === "done" ? "check" : "info"} size={14} />{msg}</div>}
        {x?.last && phase === "idle" && <span className="tiny dim">Last imported {savedAgo(x.last)} · {x.count ?? 0} so far{x.demo ? " · demo" : ""}</span>}
        <label className="row small" style={{ gap: 8 }}><input type="checkbox" checked={x?.syncDaily ?? true} onChange={(e) => sync(e.target.checked)} />Check for new bookmarks every day</label>
        <div className="row" style={{ gap: 8 }}>
          {phase === "done" && folderId ? <button className="btn primary" onClick={() => { onDone(folderId); onClose(); }}>Open X bookmarks</button>
            : st.configured && !st.connected ? <a className="btn primary" href="/api/imports/x/start">Connect X</a>
            : <button className="btn primary" disabled={phase === "importing"} onClick={run}>{x?.last ? "Import new bookmarks" : "Import bookmarks"}</button>}
          <button className="btn ghost" onClick={onClose}>Close</button>
        </div>

      </>}
    </Modal>
  );
}

/** Instagram has no API for saved posts; Instagram's own export is the clean way. Read here, in the browser. */
function IgImport({ onClose, onDone }: { onClose: () => void; onDone: () => void }) {
  const [phase, setPhase] = useState<"idle" | "reading" | "done" | "error">("idle"); const [msg, setMsg] = useState("");
  const pick = async (list: FileList | null) => {
    const files = [...(list ?? [])]; if (!files.length) return;
    setPhase("reading");
    try {
      const { items } = await readInstagramExport(files);
      if (!items.length) throw new Error("No saved posts in that export. Make sure “Saved” was ticked.");
      const groups = new Map<string, typeof items>();
      for (const it of items) { const k = it.collection ? `IG: ${it.collection}` : "Instagram saved"; groups.set(k, [...(groups.get(k) ?? []), it]); }
      let added = 0, skipped = 0;
      for (const [folder, list2] of groups) {
        const r = swipe.importItems(folder, "ads", list2.map((it) => ({ extId: `ig:${it.url}`, url: it.url, title: it.author ? `@${it.author} · ${it.kind === "reel" ? "Reel" : "Post"}` : `Instagram ${it.kind}`, type: it.kind === "reel" ? "video" as const : "image" as const, by: it.author ? `@${it.author}` : "Instagram", at: it.at || undefined, source: "instagram" as const })));
        added += r.added; skipped += r.skipped;
      }
      swipe.setImports({ instagram: { last: Date.now(), count: added } });
      setMsg(`Imported ${added} saved post${added === 1 ? "" : "s"} into ${groups.size} folder${groups.size === 1 ? "" : "s"}${skipped ? ` · ${skipped} already saved` : ""}`);
      setPhase("done");
    } catch (e) { setMsg(e instanceof Error ? e.message : "Couldn't read that file"); setPhase("error"); }
  };
  const steps = ["Open Accounts Center, then Your information and permissions", "Download your information, then Download or transfer information", "Pick your Instagram account and Some of your information: tick only Saved", "Download to device, format JSON, date range All time", "When Instagram emails you, download the ZIP and drop it here"];
  return (
    <Modal onClose={onClose}>
      <div className="spread"><h3 style={{ margin: 0 }}>Import Instagram saved posts</h3><button className="btn ghost small" onClick={onClose} aria-label="Close"><Icon name="x" size={14} /></button></div>
      <p className="small dim" style={{ margin: 0 }} title="Instagram doesn't offer saved posts through its API, so we use the export Instagram gives you. It's read in your browser; nothing is sent anywhere.">Uses Instagram&apos;s own export of your saved posts.</p>
      <details className="swdetails"><summary className="small"><Icon name="chevron" size={12} />How to get the file</summary>
        <ol className="swsteps">{steps.map((t) => <li key={t} className="small">{t}</li>)}</ol>
        <a className="btn small" style={{ alignSelf: "flex-start" }} href="https://accountscenter.instagram.com/info_and_permissions/" target="_blank" rel="noopener noreferrer">Open Accounts Center<Icon name="out" size={12} /></a>
      </details>
      <label className={`swdrop ${phase === "reading" ? "busy" : ""}`}>
        <input type="file" accept=".zip,.json,application/zip,application/json" multiple onChange={(e) => pick(e.target.files)} />
        <Icon name="file" size={16} /><span className="small">{phase === "reading" ? "Reading…" : "Drop the ZIP, or saved_posts.json and saved_collections.json"}</span><span className="tiny dim">Up to 50 MB · read in your browser</span>
      </label>
      {(phase === "done" || phase === "error") && <div className="row small" style={{ gap: 8, color: phase === "error" ? "var(--bad)" : undefined }}><Icon name={phase === "done" ? "check" : "info"} size={14} />{msg}</div>}
      <div className="row" style={{ gap: 8 }}>{phase === "done" && <button className="btn primary" onClick={() => { onDone(); onClose(); }}>Open Ads &amp; creatives</button>}<button className="btn ghost" onClick={onClose}>Close</button></div>
    </Modal>
  );
}

/** The extension's Chrome Web Store page: set NEXT_PUBLIC_CHROME_STORE_URL at build time once it's
 * published; until then the page says it's coming. Only a chromewebstore.google.com address is used.
 */
const STORE_URL = /^https:\/\/chromewebstore\.google\.com\/detail\//.test(process.env.NEXT_PUBLIC_CHROME_STORE_URL ?? "") ? process.env.NEXT_PUBLIC_CHROME_STORE_URL! : "";

function Extension() {
  const review = !!useCredits()?.review;  // the store reviewer already has it installed
  const router = useRouter(); const [copied, setCopied] = useState(false); const [asked, setAsked] = useState(false);
  const origin = typeof window === "undefined" ? "" : window.location.origin;
  // Customers see what it does and that it's coming; the load-unpacked steps are for our own team only.
  const dev = typeof window !== "undefined" && new URLSearchParams(window.location.search).get("dev") === "1";
  const steps: [string, string][] = [
    ["Get the folder", "The extension/ folder in the repo."],
    ["Open chrome://extensions", "Turn on Developer mode, top right."],
    ["Load unpacked", "Pick the extension folder. Pin it from the puzzle icon."],
    ["Local app only", "It saves to the address in its Settings: paste the address below in its Settings and allow access."],
  ];
  return (
    <div style={{ maxWidth: 680 }}>
      <PageHeader back={["/swipe", "Swipe files"]} icon={<ChromeLogo size={28} />} title="Add to Chrome" sub="Save from any site in one click" />
      <div className="swext">
        <div className="swstep"><span className="swnum"><Icon name="bookmark" size={13} /></span><div className="col" style={{ gap: 2 }}><b className="small">One click saves a picture</b><span className="small dim">Click the icon on any ad, post or page. Keep the whole screen, or drag over just the part you want.</span></div></div>
        <div className="swstep"><span className="swnum"><Icon name="folder" size={13} /></span><div className="col" style={{ gap: 2 }}><b className="small">Tagged for you</b><span className="small dim">Hook, offer, proof and more are picked automatically. It shows up here in seconds.</span></div></div>
        <div className="swstep"><span className="swnum"><Icon name="check2" size={13} /></span><div className="col" style={{ gap: 2 }}><b className="small">Private by design</b><span className="small dim" title="It can only reach the address you give it. It reads a page only when you click it there, and never your other tabs, history or form fields.">It shows your account and reads only the page you click it on.</span></div></div>
      </div>
      {review ? <div className="swaddr"><ChromeLogo size={16} /><span className="small"><b>Already added.</b> Click its icon in your toolbar to save a page.</span></div>
        : STORE_URL ? <div className="swaddr"><ChromeLogo size={16} /><span className="small"><b>On the Chrome Web Store</b></span><span className="grow" />
        <a className="btn primary small" href={STORE_URL} target="_blank" rel="noopener noreferrer"><ChromeLogo size={14} />Add to Chrome</a></div>
        : <div className="swaddr"><ChromeLogo size={16} /><span className="small"><b>Coming to the Chrome Web Store</b></span><span className="grow" />
        <button className="btn small" disabled={asked} onClick={() => { setAsked(true); act.notify("We'll show it here the day it's live"); }}>{asked ? "We'll tell you" : "Tell me when it's ready"}</button></div>}
      {dev && <details className="swdetails" style={{ marginTop: 16 }} open><summary className="small"><Icon name="chevron" size={12} />Install from the folder (GTM Engineers team)</summary>
        {steps.map(([t, d], n) => <div key={t} className="swstep"><span className="swnum">{n + 1}</span><div className="col" style={{ gap: 2 }}><b className="small">{t}</b><span className="small dim">{d}</span></div></div>)}
        <div className="swaddr"><span className="small dim">App address</span><code className="grow small">{origin}</code>
          <button className="btn small" onClick={async () => { try { await navigator.clipboard.writeText(origin); setCopied(true); setTimeout(() => setCopied(false), 1500); } catch { /* ignore */ } }}>{copied ? "Copied" : "Copy"}</button></div>
      </details>}
      <button className="btn" style={{ marginTop: 16 }} onClick={() => router.push("/swipe")}>Back to swipe files</button>
    </div>
  );
}
