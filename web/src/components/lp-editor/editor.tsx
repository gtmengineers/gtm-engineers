"use client";
// The landing page canvas editor: the real page rendered in the browser by lib/lp-render.ts, a version switcher on top
// that re-renders it as that audience's version, and click any block to change it in place.
//
// Technical rules:
//   - The page model loads ONCE on open (GET /api/abm/lp/pages/<id>); switching versions, devices, thumbnails, Show
//     changes and the section library all render in the browser. No polling.
//   - Autosave 1.5 s after the last change sends only what changed (lib/lp-edit.ts savePatch) with the page's rev; the
//     server answers 409 when someone saved since → "Someone else changed this page · Reload".
//   - Undo / redo in memory (Cmd+Z / Shift+Cmd+Z), one step per edit (typing in one field coalesces).
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { TagMenu, TagStyles, chip } from "@/components/tag-input";
import { parseTags, tagText, type TagDef } from "@/lib/abm-lp-tags";
import { FIELDS, type Kind, type LpPage } from "@/lib/lp";
import { linkProblems, publishCheck } from "@/lib/lp-publish-check";
import { isDemo } from "@/lib/mode";
import { fmtTime } from "@/lib/dates";
import type { Audience, PageVersion } from "@/lib/lp-versions";
import {
  BASE, addSection, fieldChanged, fieldIn, moveSection, setLayout, setProof, patchEmpty, removeSection, resetToBase, savePatch, sectionChanged, setHidden, setVersion, writeField,
  type EditModel, type Scope,
} from "@/lib/lp-edit";
import { AddVersion, BrandPane, ChatPane, Pop, RightPanel, SectionLibrary, SectionsPane, pageLookOf, type Msg } from "./panels";
import { ApiError, DESK, PHONE, Fonts, Scaled, VTile, api, ago, brandFor, colorOf, nameOf, renderView, sectionHtml, sectionName, toModel, useTick, versionOf, type PageModel } from "./shared";
import { PageSettings, type Domain } from "./settings";
import { uploadPicture } from "./pictures";
import { usesField } from "@/lib/lp-layouts";
import "./editor.css";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";

type Sel = { sid: string; key?: string };
type SaveState = { s: "saved" | "dirty" | "saving" | "error" | "stale"; at: number; msg?: string };
type Hist = { m: EditModel; label: string };
type Job = { id: string; kind?: "make" | "change"; instruction?: string; status: "running" | "done" | "failed"; steps: { label: string; state: "wait" | "run" | "done" | "fail" }[]; message?: string; error?: string; rev: string; canUndo?: boolean; result?: { dropped?: string[] } };
/** A job as chat messages (also the history GET …/make → { jobs }). */
const jobMsg = (j: Job): Msg => ({ who: "ai", steps: j.steps.map((x) => ({ text: x.label, done: x.state === "done", fail: x.state === "fail" })), jobId: j.id, canUndo: j.canUndo, dropped: j.result?.dropped,
  text: j.status === "running" ? "" : j.status === "failed" ? j.error ?? "That didn't work. Try again." : j.message ?? "Done. Everything else follows Base.", state: j.status === "running" ? "working" : j.status === "failed" ? "error" : "done" });

/** /pages/sample (demo): open the Fernway sample page, making it once if this workspace has none. One request in flight
 *  per tab (React runs effects twice in development; two runs must not make two pages). */
let sampleId: Promise<string> | null = null;
export function OpenSample() {
  const router = useRouter(); const [err, setErr] = useState("");
  useEffect(() => {
    // The Fernway sample is demo-only: live goes to its own Landing pages.
    if (!isDemo()) { router.replace("/pages"); return; }
    sampleId ??= (async () => {
      const { pages } = await api<{ pages: (LpPage & { sample?: boolean })[] }>("/api/abm/lp/pages");
      return (pages.find((p) => p.sample) ?? (await api<{ page: LpPage }>("/api/abm/lp/pages", { from: "sample" })).page).id;
    })();
    const mine = sampleId; mine.then((id) => { setTimeout(() => { if (sampleId === mine) sampleId = null; }, 2000); router.replace(`/pages/${id}`); }).catch((e) => { sampleId = null; setErr((e as Error).message); });
  }, [router]);
  return <div className="lpe-loading">{err || "Opening the sample page…"}</div>;
}

export function LpEditor({ id }: { id: string }) {
  const router = useRouter(); const sp = useSearchParams();
  const [data, setData] = useState<PageModel | null>(null); const [err, setErr] = useState("");
  const [model, setModelState] = useState<EditModel | null>(null);
  /** Saved since the last publish: a live page's edits wait for "Publish changes". */
  const [unpub, setUnpub] = useState(false);
  const modelRef = useRef<EditModel | null>(null); const savedRef = useRef<EditModel | null>(null); const revRef = useRef<number | undefined>(undefined);
  const [vid, setVid] = useState<string>(sp.get("v") || sp.get("version") || BASE);
  const [device, setDevice] = useState<"desk" | "phone">("desk");
  const [showChanges, setShowChanges] = useState(true);
  const [sel, setSel] = useState<Sel | null>(null);
  const [scope, setScope] = useState<Scope>("only");
  const [tab, setTab] = useState<"sections" | "chat" | "brand">("sections");
  const [pop, setPop] = useState<"" | "add" | "history" | "more" | "publish">("");
  const [library, setLibrary] = useState(false);
  const [save, setSave] = useState<SaveState>({ s: "saved", at: Date.now() });
  const [chat, setChat] = useState<Record<string, Msg[]>>({}); const [draft, setDraft] = useState(""); const [busy, setBusy] = useState(false);
  const [past, setPast] = useState<Hist[]>([]); const [future, setFuture] = useState<Hist[]>([]);
  const [naming, setNaming] = useState(false); const [toast, setToast] = useState("");
  const [settings, setSettings] = useState(sp.get("settings") === "1");
  const lastEdit = useRef<{ key: string; at: number }>({ key: "", at: 0 });
  const staleRef = useRef(false); staleRef.current = save.s === "stale";
  const busyRef = useRef(false); busyRef.current = busy;
  const histLoaded = useRef(new Set<string>());
  const autoMake = useRef(sp.get("make") === "1" ? sp.get("version") || sp.get("v") || "" : "");
  const askRef = useRef<((k: string, url: string, body: object, mine: string) => Promise<void>) | null>(null);
  // Ads → pages links here as ?version=<vid>&make=1: open that version and start Make once (the Chat shows its steps).
  useEffect(() => {
    const want = autoMake.current; const v0 = want ? model?.versions.find((x) => x.id === want) : null;
    if (!v0 || !askRef.current) return;
    autoMake.current = ""; histLoaded.current.add(v0.id);
    history.replaceState(null, "", `?v=${v0.id}`);
    void askRef.current(v0.id, `/api/abm/lp/pages/${id}/audience/${v0.id}/make`, {}, `Make the ${v0.name} version`);
  }, [model, id]);
  useTick(20_000);

  // ---- load once ----
  const adopt = useCallback((page: LpPage, resetHistory = true) => {
    const m = toModel(page);
    modelRef.current = m; savedRef.current = m; revRef.current = page.rev;
    setModelState(m); if (resetHistory) { setPast([]); setFuture([]); }
  }, []);
  const load = useCallback(async () => {
    try {
      const d = await api<PageModel>(`/api/abm/lp/pages/${id}`);
      if (d.page.site) { router.replace(`/abm/pages/${id}`); return; }
      setData(d); adopt(d.page); setSave({ s: "saved", at: Date.now() }); setErr("");
    } catch (e) { setErr((e as Error).message); }
  }, [id, adopt, router]);
  useEffect(() => { void load(); }, [load]);
  // Chat history for a version: read once when its Chat opens (GET …/make → { jobs }, newest first).
  useEffect(() => {
    if (tab !== "chat" || vid === BASE || histLoaded.current.has(vid) || !data) return;
    histLoaded.current.add(vid);
    api<{ jobs: Job[] }>(`/api/abm/lp/pages/${id}/audience/${vid}/make`).then(({ jobs }) => {
      const old: Msg[] = [...jobs].reverse().filter((j) => j.status !== "running").flatMap((j) => [{ who: "me" as const, text: j.instruction || (j.kind === "make" ? "Make this version" : "Change") }, jobMsg(j)]);
      if (old.length) setChat((c) => ({ ...c, [vid]: [...old, ...(c[vid] ?? [])] }));
    }).catch(() => {});
  }, [tab, vid, id, data]);
  useEffect(() => { if (model && vid !== BASE && !model.versions.some((v) => v.id === vid)) setVid(BASE); }, [model, vid]);

  // ---- autosave: only what changed, with the rev ----
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const inflight = useRef<Promise<void> | null>(null);
  const flush = useCallback(async (keepalive = false): Promise<void> => {
    if (timer.current) { clearTimeout(timer.current); timer.current = null; }
    if (inflight.current) { await inflight.current; }
    const cur = modelRef.current, was = savedRef.current;
    if (!cur || !was) return;
    const patch = savePatch(was, cur);
    if (patchEmpty(patch)) { setSave((s) => (s.s === "stale" ? s : { s: "saved", at: Date.now() })); return; }
    const run = (async () => {
      setSave({ s: "saving", at: Date.now() });
      try {
        if (patch.page) { const r = await api<{ page: LpPage }>(`/api/abm/lp/pages/${id}`, { ...patch.page, rev: revRef.current }, "PATCH", keepalive); revRef.current = r.page.rev; }
        for (const [v, p] of Object.entries(patch.versions)) { const r = await api<{ page: LpPage }>(`/api/abm/lp/pages/${id}/audience/${v}`, { ...p, rev: revRef.current }, "PATCH", keepalive); revRef.current = r.page.rev; }
        savedRef.current = cur; setUnpub(true);
        setSave({ s: modelRef.current === cur ? "saved" : "dirty", at: Date.now() });
      } catch (e) {
        if (e instanceof ApiError && e.status === 409) setSave({ s: "stale", at: Date.now() });
        else setSave({ s: "error", at: Date.now(), msg: (e as Error).message });
        throw e;
      }
    })();
    inflight.current = run.catch(() => {}).finally(() => { inflight.current = null; });
    await run.catch(() => {});
    if (modelRef.current !== savedRef.current && !staleRef.current) schedule();
  }, [id]); // eslint-disable-line react-hooks/exhaustive-deps
  const schedule = useCallback(() => { if (timer.current) clearTimeout(timer.current); timer.current = setTimeout(() => { void flush(); }, 1500); }, [flush]);
  useEffect(() => {
    const f = (e: BeforeUnloadEvent) => { if (modelRef.current !== savedRef.current) { void flush(true); e.preventDefault(); } };
    addEventListener("beforeunload", f); return () => removeEventListener("beforeunload", f);
  }, [flush]);

  /** Every edit goes through here: history, model, autosave. `coalesce`: typing in one field is one undo step. */
  const commit = useCallback((next: EditModel, label: string, coalesce?: string) => {
    const cur = modelRef.current; if (!cur || next === cur) return;
    const now = Date.now();
    if (!coalesce || lastEdit.current.key !== coalesce || now - lastEdit.current.at > 2000) { setPast((p) => [...p.slice(-99), { m: cur, label }]); setFuture([]); }
    lastEdit.current = { key: coalesce ?? "", at: now };
    modelRef.current = next; setModelState(next);
    setSave((s) => (s.s === "stale" ? s : { s: "dirty", at: s.at }));
    schedule();
  }, [schedule]);
  const undo = useCallback(() => { setPast((p) => { const h = p.at(-1); if (!h || !modelRef.current) return p; setFuture((f) => [...f, { m: modelRef.current!, label: h.label }]); modelRef.current = h.m; setModelState(h.m); schedule(); return p.slice(0, -1); }); lastEdit.current = { key: "", at: 0 }; }, [schedule]);
  const redo = useCallback(() => { setFuture((f) => { const h = f.at(-1); if (!h || !modelRef.current) return f; setPast((p) => [...p, { m: modelRef.current!, label: h.label }]); modelRef.current = h.m; setModelState(h.m); schedule(); return f.slice(0, -1); }); }, [schedule]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement;
      if (t.closest("input, textarea, select, [contenteditable=true]")) return;
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "z") { e.preventDefault(); if (busyRef.current) return; if (e.shiftKey) redo(); else undo(); }
      else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "y") { e.preventDefault(); redo(); }
      else if (e.key === "Escape") setSel(null);
    };
    addEventListener("keydown", k); return () => removeEventListener("keydown", k);
  }, [undo, redo]);

  // ---- render (browser only, the shared renderer) ----
  const brand = data ? brandFor(data) : null;
  const parts = data?.page.parts ?? {};
  const lib = useMemo(() => (data?.proof || data?.ebooks ? { proof: data.proof, ebooks: data.ebooks } : undefined), [data?.proof, data?.ebooks]); // eslint-disable-line react-hooks/exhaustive-deps
  const view = useMemo(() => (model && brand ? renderView(model, vid, brand, parts, { showChanges: showChanges && vid !== BASE, editable: true, scope: "lpe-cv", lib }) : null), [model, vid, brand, parts, showChanges, lib]);
  const thumbs = useMemo(() => (model && brand ? sectionHtml(renderView(model, vid, brand, parts, { scope: "lpe-sc", lib }).html) : {}), [model, vid, brand, parts, lib]);
  // The thumbnails' CSS: the base page plus the layouts this page uses (re-made only when a layout changes).
  // The hero keeps its palette, colors and look, so the outline draws in the page's own design.
  const look = useMemo(() => (model ? pageLookOf(model.sections) : undefined), [model]);
  const layoutKey = model ? model.sections.map((x) => `${x.kind}:${x.layout ?? ""}`).join() + JSON.stringify(look ?? {}) : "";
  const thumbCss = useMemo(() => (model && brand ? renderView({ ...model, sections: model.sections.map((x) => ({ ...x, f: x.kind === "hero" ? { ...(x.f.theme ? { theme: x.f.theme } : {}), ...(x.f.colors ? { colors: x.f.colors } : {}), ...(x.f.look ? { look: x.f.look } : {}) } : {} })) }, vid, brand, parts, { scope: "lpe-sc" }).css : ""), [model?.versions, vid, brand, parts, layoutKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => { setSel(null); setScope("only"); }, [vid]);

  if (err && !data) return <div className="lpe-loading"><span>{err}</span><button type="button" className="btn small" onClick={() => void load()}>Try again</button></div>;
  if (!data || !model || !view || !brand) return <div className="lpe-loading">Opening the page…</div>;

  const v = versionOf(model, vid); const vmode = !!v; const color = colorOf(model, vid);
  const nChanged = v ? Object.keys(v.overrides).length : 0;
  const switchTo = (x: string) => { setVid(x); const q = new URLSearchParams(window.location.search); if (x === BASE) q.delete("v"); else q.set("v", x); history.replaceState(null, "", `?${q.toString()}`.replace(/\?$/, "") || window.location.pathname); };
  const write = (sid: string, key: string, value: string, label = "Edit text") => commit(writeField(model, vid, sid, key, value, scope), label, `${vid}:${sid}.${key}:${scope}`);
  const flash = (t: string) => { setToast(t); setTimeout(() => setToast(""), 3200); };
  // A picture file dropped on the page: it goes into Your pictures, and into the block it was dropped on
  // when that block has one picture (top, quote, video cover) or is the logo bar; otherwise the block opens to pick where.
  const dropPicture = async (sid: string, f: File) => {
    const s = model.sections.find((x) => x.id === sid);
    let path: string; try { flash("Uploading picture…"); path = (await uploadPicture(f)).path; } catch (e) { flash((e as Error).message); return; }
    if (s && FIELDS[s.kind].some((x) => x.key === "image") && usesField(s, "image")) { write(sid, "image", path, "Swap picture"); setSel({ sid, key: "image" }); flash("Picture swapped"); return; }
    if (s?.kind === "logos") { const cur = fieldIn(model, vid, sid, "names"); write(sid, "names", [...cur.split("\n").filter((l) => l.trim()), path].join("\n"), "Add logo"); setSel({ sid, key: "names" }); flash("Logo added"); return; }
    setSel(s ? { sid } : null); flash("Added to Your pictures. Pick where it goes on the right.");
  };

  // ---- server actions (each flushes autosave first, sends the rev, then adopts the page the server returns) ----
  const serverStep = async <T extends { page: LpPage },>(fn: () => Promise<T>): Promise<T | null> => {
    await flush(); if (modelRef.current !== savedRef.current) return null;
    try { const r = await fn(); adopt(r.page); setData((d) => (d ? { ...d, page: r.page } : d)); setSave({ s: "saved", at: Date.now() }); return r; }
    catch (e) { if (e instanceof ApiError && e.status === 409) setSave({ s: "stale", at: Date.now() }); else flash((e as Error).message); return null; }
  };
  const say = (k: string, m: Msg | ((l: Msg[]) => Msg[])) => setChat((c) => ({ ...c, [k]: typeof m === "function" ? m(c[k] ?? []) : [...(c[k] ?? []), m] }));
  /** Ask the customer's Claude (pipeline/abm-lp/make.ts): POST make/change → { job }; then GET /api/abm/lp/jobs/<id>?after=<rev>,
   *  a held request that answers when the job moves (no timer). Editing pauses while it runs (the job writes this page, so
   *  an autosave in between would be refused as stale). When it's done the page model is read once. */
  const askClaude = async (k: string, url: string, body: object, mine: string) => {
    if (mine) say(k, { who: "me", text: mine });
    say(k, { who: "ai", text: "", steps: [], state: "working" });
    setBusy(true); setTab("chat");
    const upd = (f: (m: Msg) => Msg) => say(k, (l) => [...l.slice(0, -1), f(l.at(-1)!)]);
    const show = (j: Job) => upd(() => jobMsg(j));
    try {
      await flush();
      const r = await fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
      const j = await r.json().catch(() => null);
      if ((r.status === 404 || r.status === 405) && !j?.error) { upd(() => ({ who: "ai", text: "Coming in a moment: your Claude will make and change versions here. Edit on the page for now.", state: "soon" })); return; }
      if (!r.ok) { upd(() => ({ who: "ai", text: j?.error ?? "That didn't work. Try again.", state: "error", connect: j?.code === "connect_ai" })); return; }
      let job: Job = j.job; show(job);
      while (job.status === "running") { job = (await api<{ job: Job }>(`/api/abm/lp/jobs/${job.id}?after=${encodeURIComponent(job.rev)}`)).job; show(job); }
      if (job.status === "done") await load();
    } catch (e) { upd(() => ({ who: "ai", text: (e as Error).message, state: "error" })); }
    finally { setBusy(false); }
  };
  const undoJob = async (k: string, jobId: string) => {
    setBusy(true);
    try { const r = await api<{ page: LpPage; job: Job }>(`/api/abm/lp/jobs/${jobId}`, { undo: true }); adopt(r.page); setData((d) => (d ? { ...d, page: r.page } : d)); say(k, (l) => l.map((m) => (m.jobId === jobId ? { ...m, canUndo: false, text: "Undone. The version is back as it was." } : m))); }
    catch (e) { flash((e as Error).message); }
    finally { setBusy(false); }
  };
  const makeVersion = async (b: { name: string; audience: Audience; copyFrom?: string; note: string }) => {
    setBusy(true);
    const r = await serverStep(() => api<{ page: LpPage; version: PageVersion }>(`/api/abm/lp/pages/${id}/audience`, { name: b.name, audience: b.audience, copyFrom: b.copyFrom, rev: revRef.current }));
    setBusy(false);
    if (!r) return;
    setPop(""); switchTo(r.version.id);
    void askClaude(r.version.id, `/api/abm/lp/pages/${id}/audience/${r.version.id}/make`, b.note ? { instruction: b.note } : {}, b.note ? `Make the ${b.name} version: ${b.note}` : `Make the ${b.name} version`);
  };
  const deleteVersion = async () => {
    if (!v || !confirm(`Delete the ${v.name} version? Visitors who match it see Base.`)) return;
    const gone = v.id; switchTo(BASE);
    await serverStep(() => api<{ page: LpPage }>(`/api/abm/lp/pages/${id}/audience/${gone}?rev=${revRef.current ?? ""}`, undefined, "DELETE"));
  };
  const reorder = async (ids: string[]) => { await serverStep(() => api<{ page: LpPage }>(`/api/abm/lp/pages/${id}/audience`, { order: ids, rev: revRef.current }, "PUT")); };
  const publish = async (live: boolean) => {
    await flush();
    const again = data?.page.status === "live";
    try { const r = await api<{ page: LpPage }>(`/api/abm/lp/pages/${id}/publish`, { live }); setData((d) => (d ? { ...d, page: { ...d.page, status: r.page.status, publishedAt: r.page.publishedAt, published: undefined } } : d)); setUnpub(false); flash(live ? (again ? "Changes published. Visitors see them now." : "Live. Visitors see it now.") : "Unpublished."); setPop(""); }
    catch (e) { flash((e as Error).message); }
  };
  const rewrite = (sid: string, key?: string) => {
    const s = model.sections.find((x) => x.id === sid); if (!s) return;
    const f = key ? FIELDS[s.kind].find((x) => x.key === key)?.label.replace(/\s*\(.*\)/, "").toLowerCase() : "";
    setTab("chat"); setDraft(`Rewrite the ${sectionName(s.kind).toLowerCase()}${f ? ` ${f}` : ""}${v ? ` for ${v.name}` : ""}: `);
  };
  askRef.current = askClaude;
  const sendChat = (t: string) => void askClaude(vid, `/api/abm/lp/pages/${id}/audience/${vid}/change`, { instruction: t, ...(sel ? { sectionId: sel.sid } : {}) }, t);

  const visible = model.versions.slice(0, 4); const extra = model.versions.slice(4);
  const status = data.page.status;
  const pending = status === "live" && (unpub || !!data.page.published);
  // The publish check: sample people, companies, quotes, numbers, prices or placeholders left (lib/lp-publish-check.ts).
  const badLinks = linkProblems({ sections: model.sections, versions: model.versions, sample: data.page.sample });
  const problems = [...badLinks, ...publishCheck({ sections: model.sections, versions: model.versions, sample: data.page.sample, site: data.page.site })];
  const goTo = (sid: string) => { setPop(""); setSel({ sid }); document.querySelector(`.lpe-cv [data-sid="${CSS.escape(sid)}"]`)?.scrollIntoView({ block: "start", behavior: "smooth" }); };
  const checkList = problems.length > 0 && <>
    <div className="mh">{badLinks.length ? "Fix these first" : "Replace the sample words first"}</div>
    {problems.slice(0, 8).map((p, i) => <button key={`${p.sid}-${i}`} type="button" className="mi" onClick={() => goTo(p.sid)} title={p.what}><Icon name="info" size={13} /><span className="grow"><b>{p.section}</b> <span className="dim tiny">{p.what}</span></span></button>)}
    {problems.length > 8 && <div className="mi dim tiny">and {problems.length - 8} more</div>}
  </>;

  return (
    <div className="lpe">
      <TagStyles />
      <Fonts href={view.fontHref} />
      <style>{view.css}{thumbCss}</style>
      {/* ---- top bar ---- */}
      <header className="lpe-bar">
        <span className="crumb">
          <Link href="/pages" className="back"><Icon name="back" size={14} />Landing pages</Link>
          {naming ? <input className="input nm" autoFocus defaultValue={model.name} aria-label="Page name" onBlur={(e) => { const n = e.target.value.trim(); if (n && n !== model.name) commit({ ...model, name: n }, "Rename"); setNaming(false); }} onKeyDown={(e) => { if (e.key === "Enter") (e.target as HTMLInputElement).blur(); if (e.key === "Escape") setNaming(false); }} />
            : <button type="button" className="nm" onClick={() => setNaming(true)} title="Rename">{model.name}<Icon name="pen" size={12} /></button>}
          <span className={`lpe-status ${status === "live" ? "live" : ""}`}><i />{status === "live" ? "Live" : "Draft"}</span>
          <SaveLine s={save} onRetry={() => void flush()} />
          {/* The page's other screens as tabs. */}
          <nav className="lpe-ptabs" aria-label="This page"><Link href={`/pages/${id}/companies`}>Company pages</Link><Link href={`/pages/${id}/ads`}>Ads → pages</Link><Link href={`/pages/${id}/results`}>Results</Link></nav>
        </span>
        <div className="lpe-vsw" role="tablist" aria-label="Versions">
          <button type="button" role="tab" aria-selected={vid === BASE} className={vid === BASE ? "on" : ""} onClick={() => switchTo(BASE)}><VTile color={colorOf(model, BASE)} letter="B" />Base</button>
          {visible.map((x) => <button key={x.id} type="button" role="tab" aria-selected={vid === x.id} className={vid === x.id ? "on" : ""} onClick={() => switchTo(x.id)} title={x.status === "draft" ? "Draft: only you see it" : undefined}><VTile color={x.color} letter={x.letter} />{x.name}{x.status === "draft" && <span className="dr">Draft</span>}</button>)}
          {extra.some((x) => x.id === vid) && v && <button type="button" className="on"><VTile color={v.color} letter={v.letter} />{v.name}</button>}
          <span className="lpe-anchor"><button type="button" className="add lpe-addv" data-pop-anchor onClick={() => setPop(pop === "add" ? "" : "add")}><Icon name="plus" size={13} />Add version</button>
            {pop === "add" && <AddVersion m={model} accounts={data.accounts} busy={busy} onClose={() => setPop("")} onMake={(b) => void makeVersion(b)} />}</span>
          {model.versions.length > 0 && <span className="lpe-anchor"><button type="button" className="more" data-pop-anchor aria-label="All versions" onClick={() => setPop(pop === "more" ? "" : "more")}><Icon name="down" size={13} /></button>
            {pop === "more" && <Pop onClose={() => setPop("")} className="right">
              <div className="mh" title="Someone who fits more than one version sees the one highest on this list">Version order</div>
              {model.versions.map((x, i) => <div key={x.id} className="mi">
                <button type="button" className="grow" onClick={() => { switchTo(x.id); setPop(""); }}><VTile color={x.color} letter={x.letter} />{x.name}<span className="dim tiny">{x.status === "draft" ? "Draft" : "Ready"}</span></button>
                <button type="button" className="ic" aria-label="Higher priority" disabled={i === 0} onClick={() => { const o = model.versions.map((y) => y.id); [o[i - 1], o[i]] = [o[i]!, o[i - 1]!]; void reorder(o); }}><Icon name="updown" size={12} /></button>
              </div>)}
            </Pop>}</span>}
        </div>
        <span className="tools">
          <span className="seg lpe-dev"><button type="button" className={device === "desk" ? "on" : ""} onClick={() => setDevice("desk")} aria-label="Desktop" title="Desktop"><Desk /></button><button type="button" className={device === "phone" ? "on" : ""} onClick={() => setDevice("phone")} aria-label="Phone" title="Phone (390px)"><Phone /></button></span>
          <span className="lpe-anchor"><button type="button" className="btn small ghost" data-pop-anchor aria-label="History" title="Changes this session" onClick={() => setPop(pop === "history" ? "" : "history")}><Icon name="clock" size={15} /></button>
            {pop === "history" && <Pop onClose={() => setPop("")} className="right">
              <div className="mh">This session</div>
              {!past.length && <div className="mi dim tiny">No changes yet</div>}
              {[...past].reverse().slice(0, 20).map((h, i) => <button type="button" key={past.length - i} className="mi" onClick={() => { for (let j = 0; j <= i; j++) undo(); setPop(""); }}><Icon name="undo" size={12} />{h.label}<span className="dim tiny">undo to here</span></button>)}
              <div className="mi row" style={{ gap: 6 }}><button type="button" className="btn small" disabled={!past.length} onClick={undo}>Undo</button><button type="button" className="btn small" disabled={!future.length} onClick={redo}>Redo</button></div>
            </Pop>}</span>
          <button type="button" className="btn small ghost" aria-label="Search and sharing" title="Search & sharing" onClick={() => setSettings(true)}><Icon name="gear" size={15} /></button>
          <Link className="btn small" href={`/pages/${id}/preview${vid !== BASE ? `?v=${vid}` : ""}`} onClick={() => void flush()}><Icon name="eye" size={14} />Preview</Link>
          {status === "live"
            ? <span className="lpe-anchor"><button type="button" className={`btn small ${pending ? "primary" : ""}`} data-pop-anchor onClick={() => setPop(pop === "publish" ? "" : "publish")}>{pending ? "Publish changes" : "Published"}<Icon name="down" size={12} /></button>
              {pop === "publish" && <Pop onClose={() => setPop("")} className="right">
                <div className="mh">{pending ? "Live · visitors see the last published version" : "Live · up to date"}</div>
                {checkList}
                {pending && <button type="button" className="mi" disabled={problems.length > 0} onClick={() => void publish(true)}><Icon name="check" size={13} />Publish changes</button>}
                <a className="mi" href={data.url} target="_blank" rel="noreferrer"><Icon name="link" size={13} />Open the live page</a><button type="button" className="mi" onClick={() => void publish(false)}><Icon name="pause" size={13} />Unpublish</button></Pop>}</span>
            : <span className="lpe-anchor"><button type="button" className="btn small primary" data-pop-anchor onClick={() => (problems.length ? setPop(pop === "publish" ? "" : "publish") : void publish(true))} title={badLinks.length ? "A link on the page won’t work" : problems.length ? "Sample words are left on the page" : undefined}>Publish{problems.length > 0 && <Icon name="down" size={12} />}</button>
              {pop === "publish" && problems.length > 0 && <Pop onClose={() => setPop("")} className="right">{checkList}<button type="button" className="mi" disabled><Icon name="check" size={13} />Publish</button></Pop>}</span>}
        </span>
      </header>
      {settings && <PageSettings page={data.page} url={data.url} domain={(data as { domain?: Domain }).domain ?? null} onClose={() => setSettings(false)}
        onSave={async (patch) => { const r = await serverStep(() => api<{ page: LpPage }>(`/api/abm/lp/pages/${id}`, { ...patch, rev: revRef.current }, "PATCH")); if (r) { flash("Saved"); void load(); } return !!r; }} />}
      {save.s === "stale" && <div className="lpe-stale"><Icon name="info" size={14} />Someone else changed this page<button type="button" className="btn small" onClick={() => location.reload()}>Reload</button></div>}

      <div className="lpe-body withright">
        {/* ---- left: Sections | Chat | Brand ---- */}
        <aside className="lpe-left">
          <div className="lpe-tabs" role="tablist">
            {([["sections", "layers", "Sections"], ["chat", "chat", "Chat"], ["brand", "palette", "Brand"]] as const).map(([k, ic, l]) => <button key={k} type="button" role="tab" aria-selected={tab === k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}><Icon name={ic} size={14} />{l}</button>)}
          </div>
          {tab === "sections" && <SectionsPane m={model} vid={vid} thumbs={thumbs} sel={sel?.sid ?? null} onSelect={(sid) => { setSel({ sid }); document.querySelector(`.lpe-cv [data-sid="${CSS.escape(sid)}"]`)?.scrollIntoView({ block: "start", behavior: "smooth" }); }}
            onHide={(sid, h) => commit(setHidden(model, vid, sid, h), h ? "Hide section" : "Show section")} onMove={(sid, to) => commit(moveSection(model, sid, to), "Move section")} onAdd={() => setLibrary(true)} />}
          {tab === "chat" && <ChatPane msgs={chat[vid] ?? []} vname={nameOf(model, vid)} busy={busy} draft={draft} setDraft={setDraft} onSend={sendChat} onUndo={(j) => void undoJob(vid, j)} base={vid === BASE} />}
          {tab === "brand" && <BrandPane brand={brand} />}
        </aside>

        {/* ---- canvas ---- */}
        <main className={`lpe-canvas${vmode ? " vmode" : ""}`} style={{ ["--vc" as string]: color }} onClick={(e) => { if (e.target === e.currentTarget) setSel(null); }}>
          {/* The strip and the right panel are always there (Base too), so switching versions never moves the page. */}
          {!v && <div className="lpe-vstrip base"><span>Editing <b>Base</b> · what everyone else sees{model.versions?.length ? ` · ${model.versions.length} ${model.versions.length === 1 ? "version changes" : "versions change"} parts of it` : ""}</span><span className="sp" /></div>}
          {v && <div className="lpe-vstrip" style={{ background: v.color }}>
            <span>{busy ? <>Your Claude is changing <b>{v.name}</b>…</> : <>Editing <b>{v.name}</b> · {nChanged} {nChanged === 1 ? "block" : "blocks"} changed{v.status === "draft" ? " · Draft" : ""}</>}</span><span className="sp" />
            <button type="button" className={`tog${showChanges ? " on" : ""}`} onClick={() => setShowChanges(!showChanges)} aria-pressed={showChanges}><span className="sw" />Show changes</button>
            <Link className="tog" href={`/pages/${id}/compare?v=${v.id}`} onClick={() => void flush()}><Icon name="columns" size={13} />Compare with Base</Link>
          </div>}
          <div inert={busy} className={busy ? "lpe-locked" : undefined}><Canvas key={device} view={view} device={device} model={model} vid={vid} sel={sel} setSel={setSel}
            onText={(sid, key, value) => write(sid, key, value)} onReset={(sid, key) => commit(resetToBase(model, vid, sid, key), "Reset to Base")}
            onRewrite={rewrite} onPicture={(sid, illo) => commit(writeField(model, vid, sid, "illo", illo, scope), "Swap picture")} scope={scope}
            onFocusField={(sid, key) => setSel({ sid, key })} onDropPicture={(sid, f) => void dropPicture(sid, f)} /></div>
        </main>

        {<div inert={busy} className="lpe-rwrap"><RightPanel m={model} vid={vid} sel={sel} scope={scope} setScope={setScope} brand={brand} accounts={data.accounts} parts={parts}
          onField={(sid, key, val) => write(sid, key, val, key === "illo" || key === "image" ? "Swap picture" : "Edit text")} onReset={(sid, key) => commit(resetToBase(model, vid, sid, key), "Reset to Base")}
          onAccent={(c) => v && commit(setVersion(model, v.id, { accent: c }), "Accent color")} onRewrite={rewrite}
          onHide={(sid, h) => commit(setHidden(model, vid, sid, h), h ? "Hide section" : "Show section")} onRemove={(sid) => { commit(removeSection(model, sid), "Remove section"); setSel(null); }}
          onVersion={(p) => v && commit(setVersion(model, v.id, p), "Version settings", `ver:${v.id}:${Object.keys(p).join()}`)} onDeleteVersion={() => void deleteVersion()}
          onReady={(r) => v && commit(setVersion(model, v.id, { status: r ? "ready" : "draft" }), r ? "Version ready" : "Version back to draft")}
          proof={data.proof && !Array.isArray(data.proof) ? data.proof : undefined} ebooks={data.ebooks} onProof={(sid, ids) => commit(setProof(model, vid, sid, ids), "Pick proof")}
          onPalette={(sid, p) => { let next = model; for (const k of ["theme", "colors", "look"] as const) next = writeField(next, vid, sid, k, p[k], "all"); commit(next, "Change colors"); }}
          onLayout={(sid, k) => { commit(setLayout(model, sid, k, brand.name), "Change layout"); if (v) flash("Layout changed on Base: it’s the same in every version"); }} /></div>}
      </div>
      {library && <SectionLibrary brand={brand} accent={v?.accent} look={look} onClose={() => setLibrary(false)} onAdd={(k: Kind, layout: string) => { const r = addSection(model, k, sel?.sid ?? model.sections.at(-1)?.id, brand.name, layout); commit(r.model, "Add section"); setLibrary(false); setSel({ sid: r.id }); setTimeout(() => document.querySelector(`.lpe-cv [data-sid="${r.id}"]`)?.scrollIntoView({ block: "center", behavior: "smooth" }), 80); }} />}
      <LiveStatus className="lpe-toast">{toast}</LiveStatus>
    </div>
  );
}

export const Desk = () => <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></svg>;
export const Phone = () => <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><rect x="7" y="3" width="10" height="18" rx="2" /><path d="M11 18h2" /></svg>;

function SaveLine({ s, onRetry }: { s: SaveState; onRetry: () => void }) {
  if (s.s === "saving") return <span className="lpe-save">Saving…</span>;
  if (s.s === "dirty") return <span className="lpe-save">Unsaved</span>;
  if (s.s === "error") return <span className="lpe-save er" title={s.msg}>Not saved · <button type="button" className="lnk" onClick={onRetry}>Retry</button></span>;
  if (s.s === "stale") return <span className="lpe-save er">Not saved</span>;
  return <span className="lpe-save" title={fmtTime(s.at)}>Saved {ago(s.at)}</span>;
}

// ---- the canvas: the real page, hover/select, inline text, tags as chips ------------------------------------------------------
type Rect = { x: number; y: number; w: number; h: number };
function Canvas({ view, device, model, vid, sel, setSel, onText, onReset, onRewrite, onPicture, onFocusField, onDropPicture, scope }: {
  view: { html: string; changed: string[]; hidden: string[] }; device: "desk" | "phone"; model: EditModel; vid: string; sel: Sel | null; setSel: (s: Sel | null) => void;
  onText: (sid: string, key: string, v: string) => void; onReset: (sid: string, key?: string) => void; onRewrite: (sid: string, key?: string) => void; onPicture: (sid: string, illo: string) => void;
  onFocusField: (sid: string, key: string) => void; onDropPicture: (sid: string, f: File) => void; scope: Scope;
}) {
  const frame = useRef<HTMLDivElement>(null); const box = useRef<HTMLDivElement | null>(null);
  const editing = useRef<{ el: HTMLElement; sid: string; key: string; nested: HTMLElement[] } | null>(null);
  const range = useRef<Range | null>(null);
  const htmlRef = useRef(view.html); htmlRef.current = view.html;
  const [hover, setHover] = useState<Sel | null>(null);
  const [rects, setRects] = useState<{ hover?: Rect; sel?: Rect }>({});
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const [pics, setPics] = useState(false); const upRef = useRef<HTMLInputElement>(null);
  const [, bump] = useState(0);
  const v = versionOf(model, vid);

  const find = useCallback((s: Sel | null) => {
    if (!s || !box.current) return null;
    return (s.key ? box.current.querySelector<HTMLElement>(`[data-k="${CSS.escape(`${s.sid}.${s.key}`)}"]`) : null) ?? box.current.querySelector<HTMLElement>(`[data-sid="${CSS.escape(s.sid)}"]`);
  }, []);
  const measure = useCallback(() => {
    const f = frame.current?.getBoundingClientRect(); if (!f) return;
    const r = (el: HTMLElement | null): Rect | undefined => { if (!el) return undefined; const b = el.getBoundingClientRect(); return { x: Math.round(b.left - f.left), y: Math.round(b.top - f.top), w: Math.round(b.width), h: Math.round(b.height) }; };
    const next = { hover: hover && (hover.sid !== sel?.sid || hover.key !== sel?.key) ? r(find(hover)) : undefined, sel: r(find(sel)) };
    setRects((cur) => (JSON.stringify(cur) === JSON.stringify(next) ? cur : next));
  }, [hover, sel, find]);

  // Paint the page; never while a field is being typed in (the person's caret stays put).
  useLayoutEffect(() => { if (!editing.current && box.current) box.current.innerHTML = view.html; measure(); }, [view.html]); // eslint-disable-line react-hooks/exhaustive-deps
  useLayoutEffect(measure, [measure]);
  useEffect(() => { const ro = new ResizeObserver(measure); if (frame.current) ro.observe(frame.current); return () => ro.disconnect(); }, [measure]);
  useEffect(() => { setPics(false); }, [sel?.sid]);

  const raw = (sid: string, key: string) => {
    const s = model.sections.find((x) => x.id === sid); const o = v?.overrides[sid];
    return o?.fields?.[key] ?? s?.f[key] ?? "";
  };
  const serialize = (el: HTMLElement): string => {
    let out = "";
    el.childNodes.forEach((c) => {
      if (c.nodeType === 3) out += c.nodeValue ?? "";
      else if (c instanceof HTMLElement) { if (c.dataset.k) return; if (c.dataset.key) out += tagText(c.dataset.key, c.dataset.fb ?? ""); else if (c.tagName === "BR") out += " "; else out += serialize(c); }
    });
    return out.replace(/ /g, " ").replace(/\s+/g, " ").trim();
  };
  const emit = () => { const e = editing.current; if (e) onText(e.sid, e.key, serialize(e.el)); };
  const saveRange = () => { const s = getSelection(); if (s?.rangeCount && editing.current?.el.contains(s.getRangeAt(0).startContainer)) range.current = s.getRangeAt(0).cloneRange(); };
  const finish = () => {
    const e = editing.current; if (!e) return;
    editing.current = null; setMenu(null);
    if (box.current) box.current.innerHTML = htmlRef.current;
    bump((x) => x + 1); requestAnimationFrame(measure);
  };
  const startEdit = (s: Sel, withMenu = false) => {
    if (!s.key) return;
    const el = find(s); if (!el || el.dataset.k !== `${s.sid}.${s.key}`) return;
    if (editing.current?.el === el) { if (withMenu) openMenu(); return; }
    finish();
    const el2 = find(s)!; // re-found after the repaint
    const nested = [...el2.querySelectorAll<HTMLElement>(":scope > [data-k]")];
    el2.textContent = "";
    for (const g of parseTags(raw(s.sid, s.key!))) el2.append(g.t === "text" ? document.createTextNode(g.v) : chip(g.key, g.fb));
    for (const n of nested) { n.contentEditable = "false"; el2.append(document.createTextNode(" "), n); }
    el2.contentEditable = "true"; el2.spellcheck = true; el2.classList.add("lpe-editing");
    editing.current = { el: el2, sid: s.sid, key: s.key!, nested };
    el2.focus();
    // Caret at the end of the field's own words (before a nested part such as the headline’s colored end).
    const r = document.createRange();
    if (nested.length && nested[0]!.previousSibling) r.setStartBefore(nested[0]!.previousSibling); else { r.selectNodeContents(el2); r.collapse(false); }
    r.collapse(true); const sl = getSelection(); sl?.removeAllRanges(); sl?.addRange(r); range.current = r;
    onFocusField(s.sid, s.key!);
    if (withMenu) openMenu();
  };
  const openMenu = () => {
    saveRange();
    const f = frame.current!.getBoundingClientRect(); const rr = range.current?.getBoundingClientRect(); const el = editing.current?.el.getBoundingClientRect();
    const at = rr && rr.height ? rr : el; if (!at) return;
    setMenu({ x: Math.max(8, Math.min(at.left - f.left, f.width - 400)), y: at.bottom - f.top + 6 });
  };
  const insertTag = (t: TagDef) => {
    const e = editing.current; if (!e) return;
    e.el.focus();
    let r = range.current; if (!r || !e.el.contains(r.startContainer)) { r = document.createRange(); r.selectNodeContents(e.el); r.collapse(false); }
    const c = chip(t.key, t.fallback); r.deleteContents(); r.insertNode(c);
    const sp = document.createTextNode(" "); c.after(sp);
    const nr = document.createRange(); nr.setStart(sp, 1); nr.collapse(true); const s = getSelection(); s?.removeAllRanges(); s?.addRange(nr); range.current = nr;
    setMenu(null); emit();
  };

  const target = (t: EventTarget | null): Sel | null => {
    const el = t as HTMLElement | null; if (!el?.closest || !box.current?.contains(el)) return null;
    const k = el.closest<HTMLElement>("[data-k]"); const sec = el.closest<HTMLElement>("[data-sid]");
    if (k?.dataset.k) { const [sid, key] = k.dataset.k.split("."); return { sid: sid!, key }; }
    return sec?.dataset.sid ? { sid: sec.dataset.sid } : null;
  };
  const selEl = sel ? model.sections.find((x) => x.id === sel.sid) : null;
  const selName = selEl ? `${sectionName(selEl.kind)}${sel?.key ? ` · ${FIELDS[selEl.kind].find((f) => f.key === sel.key)?.label.replace(/\s*\(.*\)/, "").toLowerCase() ?? sel.key}` : ""}` : "";
  const changedSel = !!(v && sel && (sel.key ? fieldChanged(model, vid, sel.sid, sel.key) : sectionChanged(model, vid, sel.sid)));
  const tbTop = rects.sel ? (rects.sel.y > 70 ? rects.sel.y - 62 : rects.sel.y + rects.sel.h + 8) : 0;

  return (
    <div className={`lpe-stage ${device}`}>
      <div ref={frame} className={`lpe-frame ${device}${v ? " vmode" : ""}`} style={{ ["--vc" as string]: v?.color }}>
        {v && <span className="lpe-vchip" style={{ background: v.color }}>{v.letter} · {v.name}</span>}
        <div className="lpe-clip">
          <Scaled width={device === "desk" ? DESK : PHONE} className="lpe-cv" onScale={() => requestAnimationFrame(measure)}>
            <div ref={box} className="lpe-box"
              onMouseMove={(e) => { const t = target(e.target); if (t?.sid !== hover?.sid || t?.key !== hover?.key) setHover(t); }}
              onMouseLeave={() => setHover(null)}
              onDragOver={(e) => { if (![...e.dataTransfer.items].some((i) => i.kind === "file")) return; e.preventDefault(); e.dataTransfer.dropEffect = "copy"; const t = target(e.target); if (t?.sid !== hover?.sid) setHover(t ? { sid: t.sid } : null); }}
              onDrop={(e) => { const f = [...e.dataTransfer.files].find((x) => x.type.startsWith("image/")); if (!f) return; e.preventDefault(); const t = target(e.target); if (t) onDropPicture(t.sid, f); }}
              onClick={(e) => {
                const inEdit = editing.current?.el.contains(e.target as Node); if (inEdit) return;
                e.preventDefault(); const t = target(e.target);
                if (t && sel && t.sid === sel.sid && t.key && t.key === sel.key) { startEdit(t); return; }
                finish(); setSel(t);
              }}
              onDoubleClick={(e) => { const t = target(e.target); if (t?.key) { setSel(t); startEdit(t); } }}
              onSubmit={(e) => e.preventDefault()}
              onInput={() => emit()}
              onKeyDown={(e) => {
                if (!editing.current) return;
                if (e.key === "Enter" || e.key === "Escape") { e.preventDefault(); emit(); finish(); }
                else if (e.key === "{" || e.key === "/") { e.preventDefault(); openMenu(); }
              }}
              onKeyUp={saveRange} onMouseUp={saveRange}
              onBlur={() => { if (!menu) setTimeout(() => { if (editing.current && !editing.current.el.contains(document.activeElement) && !document.querySelector(".lpe-tagm")) finish(); }, 0); }}
              onPaste={(e) => { if (!editing.current) return; e.preventDefault(); document.execCommand("insertText", false, e.clipboardData.getData("text/plain").replace(/\s*\n\s*/g, " ")); }} />
          </Scaled>
        </div>
        {rects.hover && <div className="lpe-hov" style={{ left: rects.hover.x, top: rects.hover.y, width: rects.hover.w, height: rects.hover.h }} />}
        {rects.sel && <>
          <div className={`lpe-selbox${editing.current ? " ed" : ""}`} style={{ left: rects.sel.x, top: rects.sel.y, width: rects.sel.w, height: rects.sel.h }}><span className="nm">{selName}</span></div>
          {!editing.current && sel && <div className="lpe-tb" style={{ left: Math.max(4, rects.sel.x), top: tbTop }} onMouseDown={(e) => e.preventDefault()}>
            {sel.key && <button type="button" onClick={() => startEdit(sel)}><Icon name="type" size={13} />Edit text</button>}
            {sel.key && <button type="button" onClick={() => startEdit(sel, true)}><Icon name="plus" size={13} />Insert tag</button>}
            <button type="button" onClick={() => onRewrite(sel.sid, sel.key)}><Icon name="sparkles" size={13} />Rewrite</button>
            {selEl?.kind === "hero" && <span className="lpe-anchor"><button type="button" onClick={() => setPics(!pics)}><Icon name="image" size={13} />Swap picture</button>
              {pics && <span className="lpe-pics"><button type="button" onClick={() => upRef.current?.click()}>Upload…</button>{["", "factory", "bank", "office"].map((k) => <button type="button" key={k} onClick={() => { onPicture(sel.sid, k); setPics(false); }}>{k ? k[0]!.toUpperCase() + k.slice(1) : "None"}</button>)}
                <input ref={upRef} type="file" accept="image/png,image/jpeg,image/webp" hidden onChange={(e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) { onDropPicture(sel.sid, f); setPics(false); } }} /></span>}</span>}
            {changedSel && <button type="button" onClick={() => onReset(sel.sid, sel.key)}><Icon name="undo" size={13} />Reset to base</button>}
          </div>}
          {editing.current && scope === "all" && v && <div className="lpe-scopehint" style={{ left: rects.sel.x, top: rects.sel.y + rects.sel.h + 6 }}>Changes Base · every version without its own words</div>}
        </>}
        {menu && <div className="lpe-tagm" style={{ left: menu.x, top: menu.y }}><TagMenu onPick={insertTag} onClose={() => { setMenu(null); editing.current?.el.focus(); }} style={{ position: "static", width: 380, maxWidth: 380, margin: 0 }} /></div>}
      </div>
    </div>
  );
}
