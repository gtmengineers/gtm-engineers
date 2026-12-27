"use client";
// Shared bits of the Pages screens: the API helper, the page model loaded once per screen, the crumb bar, version chips,
// status pills, company logo tiles and the few icons the app's set doesn't have.
import "@/app/pages-lp.css";
import Link from "next/link";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Icon } from "@/components/icons";
import type { Chip, PageModel, StatusKey } from "@/lib/lp-gallery";
import { STATUS_LABEL, STATUS_TONE } from "@/lib/lp-gallery";
import { initialsOf, inkOf, isDemoDomain, isPlaceholderIcon, logoSrc } from "@/lib/logo";

export async function api<T>(path: string, body?: unknown, method = "POST"): Promise<T> {
  const r = await fetch(path, body === undefined && method === "GET" ? { cache: "no-store" } : { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body ?? {}) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) { const e = new Error(j?.error ?? "That didn't work. Try again.") as Error & { status?: number }; e.status = r.status; throw e; }
  return j as T;
}
/** Making a page when Landing pages isn't switched on for the company (403 "Locked…"): what to do, in one line. Designs stay
 *  open to every member; only making a page is gated. */
export const createError = (e: unknown): string => {
  const x = e as Error & { status?: number };
  return x?.status === 403 && /^Locked/.test(x.message) ? "Ask your GTM Engineers contact to switch on Landing pages" : (x?.message ?? "That didn't work. Try again.");
};
/** GET once on open; `reload` after the person changes something. No polling. */
export function useOnce<T>(path: string): { v: T | null; err: string; reload: () => void; set: (f: (v: T) => T) => void } {
  const [v, setV] = useState<T | null>(null); const [err, setErr] = useState("");
  const reload = useCallback(() => { api<T>(path, undefined, "GET").then((x) => { setV(x); setErr(""); }).catch((e) => setErr((e as Error).message)); }, [path]);
  useEffect(reload, [reload]);
  const set = useCallback((f: (v: T) => T) => setV((cur) => (cur ? f(cur) : cur)), []);
  return { v, err, reload, set };
}
export const useModel = (id: string) => useOnce<PageModel>(`/api/abm/lp/pages/${id}`);
export const copy = (t: string) => { void navigator.clipboard?.writeText(t); };

// ---- icons the app's set lacks -----------------------------------------------------------------------------------------
const svg = (d: ReactNode, size = 15) => <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{d}</svg>;
export const IDesk = ({ s = 15 }: { s?: number }) => svg(<><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></>, s);
export const IPhone = ({ s = 15 }: { s?: number }) => svg(<><rect x="7" y="2.5" width="10" height="19" rx="2.5" /><path d="M11 18.5h2" /></>, s);
export const IBoth = ({ s = 15 }: { s?: number }) => svg(<><rect x="2" y="5" width="13" height="10" rx="1.5" /><rect x="17" y="8" width="5" height="11" rx="1.2" /><path d="M6 19h5" /></>, s);
export const IAd = ({ s = 15 }: { s?: number }) => svg(<><rect x="3" y="5" width="18" height="14" rx="2" /><path d="M7 15l2.5-6L12 15M7.8 13h3.4M15 9v6h1.5a2 2 0 0 0 2-2v-2a2 2 0 0 0-2-2Z" /></>, s);
export const IUpload = ({ s = 15 }: { s?: number }) => svg(<><path d="M12 15V4M7 9l5-5 5 5M4 15v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4" /></>, s);
export const IExt = ({ s = 15 }: { s?: number }) => svg(<><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" /></>, s);
export const ILeft = ({ s = 15 }: { s?: number }) => svg(<path d="M15 18l-6-6 6-6" />, s);
export const IRight = ({ s = 15 }: { s?: number }) => svg(<path d="M9 18l6-6-6-6" />, s);
export const ILock = ({ s = 12 }: { s?: number }) => svg(<><rect x="5" y="11" width="14" height="9" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></>, s);

// ---- small pieces ---------------------------------------------------------------------------------------------------------
export const Letter = ({ c, small }: { c: Chip; small?: boolean }) => <span className={`lt${small ? " s" : ""}`} style={{ background: c.color }} title={c.name}>{c.letter}</span>;
export const VDot = ({ c, suffix = "" }: { c: Chip; suffix?: string }) => <span className="vdot"><i style={{ background: c.color }} />{c.name}{suffix}</span>;
export function Pill({ s, float, children }: { s: StatusKey | "draft" | "pagelive"; float?: boolean; children?: ReactNode }) {
  const tone = s === "draft" ? "mute" : s === "pagelive" ? "good" : STATUS_TONE[s];
  return <span className={`pill ${tone}${float ? " float" : ""}`}><i />{children ?? (s === "draft" ? "Draft" : s === "pagelive" ? "Live" : STATUS_LABEL[s])}</span>;
}
/** A company's logo tile: their logo when there's a real one, else initials on a stable color. The icon service's
 *  globe (a 16 px answer for a domain it doesn't know) counts as no logo (lib/logo.ts); made-up demo domains never ask. */
export function Logo({ name, src, domain, small }: { name: string; src?: string; domain?: string; small?: boolean }) {
  const url = logoSrc({ src, domain }, isDemoDomain);
  const [st, setSt] = useState<{ url: string; s: "load" | "ok" | "bad" }>({ url, s: "load" });
  const s = st.url === url ? st.s : "load";
  const show = !!url && s !== "bad";
  return <span className={`logo colog${small ? " sm" : ""}`} style={s === "ok" ? undefined : { background: inkOf(name) }} title={name}>
    {s !== "ok" && initialsOf(name)}
    {show && <img src={url} alt="" referrerPolicy="no-referrer" loading="lazy" style={s === "ok" ? undefined : { position: "absolute", visibility: "hidden" }}
      onLoad={(e) => setSt({ url, s: isPlaceholderIcon(url, e.currentTarget.naturalWidth) ? "bad" : "ok" })} onError={() => setSt({ url, s: "bad" })} />}</span>;
}

/** The bar on top of a page's screens: back to Pages, the page, its state, the other screens. */
export function Crumb({ m, here, dark }: { m: PageModel; here: "companies" | "preview"; dark?: boolean }) {
  const id = m.page.id;
  return (
    <div className="spread" style={{ gap: 10, flexWrap: "wrap" }}>
      <span className="crumb"><Link href="/pages" className="row" style={{ gap: 4 }}><Icon name="back" size={14} />Landing pages</Link><b>{m.page.name}</b><Pill s={m.page.status === "live" ? "pagelive" : "draft"} /></span>
      <span className="acts">
        <Link className={dark ? "dbtn" : "btn small"} href={`/pages/${id}`}><Icon name="pen" size={14} />Edit page</Link>
        {here !== "companies" && <Link className={dark ? "dbtn" : "btn small"} href={`/pages/${id}/companies`}><Icon name="users" size={14} />Company pages</Link>}
        {here !== "preview" && <Link className={dark ? "dbtn" : "btn small"} href={`/pages/${id}/preview`}><Icon name="eye" size={14} />Preview</Link>}
        <Link className={dark ? "dbtn" : "btn small"} href={`/pages/${id}/ads`}><Icon name="megaphone" size={14} />Ads → pages</Link>
        <Link className={dark ? "dbtn" : "btn small"} href={`/pages/${id}/results`}><Icon name="trending" size={14} />Results</Link>
      </span>
    </div>
  );
}
