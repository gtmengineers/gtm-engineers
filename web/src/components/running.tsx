"use client";
// Running (C2): one button in the top bar while anything is in progress (tables filling, plays,
// pictures, presenter videos, research, syncs, Meta changes, pages being written). Opens the list with progress and
// Stop where stopping really stops something. Hidden when nothing runs.
import Link from "next/link";
import { usePathname } from "next/navigation";
import { useCallback, useEffect, useRef, useState } from "react";
import { everyVisible } from "@/lib/poll";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { Icon } from "./icons";
import { needsMeaning, outlineWaits } from "@/lib/page-review";

type Item = { id: string; kind: string; title: string; detail?: string; href: string; started_at: string; done?: number; total?: number; pct?: number | null; stop?: string };

const since = (iso: string) => { const m = Math.round((Date.now() - new Date(iso).getTime()) / 60_000); return m < 1 ? "just now" : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`; };
const ICON: Record<string, string> = { table: "table", play: "play", pictures: "image", video: "video", research: "search", sync: "refresh", meta: "megaphone", page: "pen" };

export function RunningButton() {
  const s = useStore(); const path = usePathname();
  const [server, setServer] = useState<Item[]>([]); const [open, setOpen] = useState(false);
  const [msg, setMsg] = useState<string | null>(null); const [busy, setBusy] = useState("");
  const ref = useRef<HTMLSpanElement>(null);
  const load = useCallback(() => { if (!isLive()) return; fetch("/api/running", { cache: "no-store" }).then((r) => r.ok ? r.json() : null).then((j) => { if (j?.items) setServer(j.items); }).catch(() => {}); }, []);
  useEffect(() => { load(); return everyVisible(load, open || server.length ? 8_000 : 45_000); }, [load, open, server.length]);
  useEffect(() => setOpen(false), [path]);
  useEffect(() => { if (!open) return; const away = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", away); return () => document.removeEventListener("mousedown", away); }, [open]);

  // Pages your AI is researching or writing (kept in this browser). Never one waiting on you: an outline to approve or
  // a meaning to pick is "waiting on you", not running.
  const pages: Item[] = (s.pages ?? []).filter((p) => ["researching", "writing", "changes"].includes(p.state) && !outlineWaits(s, p) && !needsMeaning(p)).map((p) => ({
    id: `page:${p.id}`, kind: "page", title: `${p.state === "researching" ? "Researching" : p.state === "changes" ? "Making changes to" : "Writing"} “${p.outline?.title ?? p.planTitle ?? p.keyword}”`, href: `/content/${p.id}`, started_at: "",
  }));
  const items = [...server, ...pages];
  if (!items.length) return null;

  const stop = async (it: Item) => {
    setBusy(it.id); setMsg(null);
    const r = await fetch("/api/running", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id: it.id }) }).catch(() => null);
    const j = r ? await r.json().catch(() => ({})) : {}; setBusy("");
    if (!r?.ok) setMsg(j.error ?? "Couldn't stop it · try again"); else { setServer((x) => x.filter((y) => y.id !== it.id)); load(); }
  };
  return (
    <span ref={ref} className="helpm">
      <button className="run-pill" aria-expanded={open} aria-haspopup="menu" title="What's running now" aria-label={`${items.length} running`} onClick={() => setOpen(!open)}><span className="run-spin" aria-hidden /><b>{items.length}</b><span className="tblabel"> running</span></button>
      {open && <span className="wmenu run-menu" role="menu">
        <span className="wghead">Running now</span>
        {items.map((it) => {
          const pct = it.pct ?? (it.total ? Math.round(((it.done ?? 0) / it.total) * 100) : null);
          return (
            <span key={it.id} className="run-item">
              <Icon name={ICON[it.kind] ?? "sparkles"} size={15} />
              <span className="run-main">
                <Link href={it.href} className="run-title" title={it.title}>{it.title}</Link>
                <span className="tiny dim">{[it.detail, it.total ? `${it.done ?? 0} of ${it.total}` : null, it.started_at ? since(it.started_at) : null].filter(Boolean).join(" · ")}</span>
                {pct != null && <span className="run-bar" aria-label={`${pct}% done`}><span style={{ width: `${Math.max(3, Math.min(100, pct))}%` }} /></span>}
              </span>
              {it.stop && <button className="btn small ghost" disabled={busy === it.id} onClick={() => stop(it)}>{busy === it.id ? "Stopping…" : it.stop}</button>}
            </span>);
        })}
        {msg && <span className="tiny" role="alert" style={{ color: "var(--er)", padding: "4px 14px" }}>{msg}</span>}
        <span className="wfoot"><span className="small dim">Finished work is in Activity</span><Link href="/activity" className="btn small">Open Activity</Link></span>
      </span>}
    </span>
  );
}
