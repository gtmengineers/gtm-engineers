"use client";
// Competitors › Accounts. Copied from Rival IQ's Companies page (help.rivaliq.com, "How do I correct company
// names and handles"): a row per company, a column per channel, a tick in each column header to track it for everyone,
// a check where we found the account and an empty circle where we didn't. Clicking a check shows the account we matched
// and "Change"; clicking a circle says "We didn't find X on LinkedIn. Already know the page? Add it now". This is the
// one place a competitor's accounts are set. Only what we really found or what was pasted shows; nothing is made up.
import { useEffect, useRef, useState } from "react";
import Link from "next/link";
import { Favicon } from "@/components/datatable";
import { ToolLogo } from "@/components/tool-logo";
import { Icon } from "@/components/icons";
import { act } from "@/lib/store";
import { nameOf } from "@/lib/competitors";
import { People, post, type Comp, type TrackData } from "@/components/competitor-tracking";
import type { TrackKind } from "@/lib/competitor-presets";

type Col = { key: "website" | "linkedin" | "li_ads" | "g_ads" | "meta_ads" | "tt_ads" | "people"; label: string; logo: React.ReactNode; track: TrackKind; paste?: "linkedin" | "google" | "meta"; on: string; what: string; hint?: string };
const COLS: Col[] = [
  { key: "website", label: "Website", logo: <Icon name="globe" size={14} />, track: "changes", on: "their website", what: "website" },
  { key: "linkedin", label: "LinkedIn page", logo: <ToolLogo name="linkedin" size={14} />, track: "linkedin", paste: "linkedin", on: "LinkedIn", what: "LinkedIn page", hint: "linkedin.com/company/…" },
  { key: "li_ads", label: "LinkedIn ads", logo: <ToolLogo name="linkedin" size={14} />, track: "li_ads", paste: "linkedin", on: "LinkedIn's Ad Library", what: "LinkedIn page", hint: "linkedin.com/company/… or their Ad Library link" },
  { key: "g_ads", label: "Google ads", logo: <ToolLogo name="google" size={14} />, track: "g_ads", paste: "google", on: "Google's Ads Transparency", what: "Ads Transparency page", hint: "adstransparency.google.com/…" },
  { key: "meta_ads", label: "Meta ads", logo: <ToolLogo name="meta" size={14} />, track: "meta_ads", paste: "meta", on: "Facebook", what: "Facebook Page", hint: "facebook.com/…" },
  { key: "tt_ads", label: "TikTok ads", logo: <ToolLogo name="tiktok" size={14} />, track: "tt_ads", on: "TikTok's ad library (searched by their website)", what: "TikTok account" },
  { key: "people", label: "People", logo: <Icon name="users" size={14} />, track: "people", on: "LinkedIn", what: "people" },
];

const host = (u: string) => u.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/$/, "");
const k = (v: number) => (v >= 1e4 ? `${Math.round(v / 1e3)}K` : v >= 1e3 ? `${Math.round(v / 100) / 10}K` : String(v));
const nameFor = (c: Comp) => (c.name && c.name.length <= 40 ? c.name : nameOf(c.domain));
const when = (at: string | null) => (at ? new Date(at).toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" }) : null);

/** Found, and what to show for it. Only real reads: a null means we have nothing. */
function found(c: Comp, col: Col): { ok: boolean; short?: string } {
  const s = c.show;
  if (col.key === "website") return { ok: true };
  if (col.key === "linkedin") return { ok: !!s.linkedin.url, short: s.linkedin.followers ? k(s.linkedin.followers) : undefined };
  if (col.key === "people") { const on = (c.people ?? []).filter((p) => p.on).length; return { ok: (c.people ?? []).length > 0, short: c.people?.length ? `${on}/${c.people.length}` : undefined }; }
  const w = s[col.key as "li_ads" | "g_ads" | "meta_ads" | "tt_ads"];
  const ok = col.key === "meta_ads" ? !!(w?.page || w?.name) : !!(w?.name || w?.id);
  return { ok, short: ok && w?.n != null ? k(w.n) : undefined };
}

export function AccountsGrid({ data, reload, focus, finding = [] }: { data: TrackData; reload: () => Promise<void>; focus?: string | null; finding?: string[] }) {
  const [open, setOpen] = useState<{ d: string; col: Col["key"] } | null>(null);
  const [busy, setBusy] = useState(""); const [rm, setRm] = useState<string | null>(null);
  const rows = data.competitors;
  const live = rows.filter((c) => !c.paused);
  const allOn = (t: TrackKind) => live.length > 0 && live.every((c) => c.track[t]);
  const tickCol = async (t: TrackKind) => { const on = !allOn(t); setBusy(t); await Promise.all(live.filter((c) => c.track[t] !== on).map((c) => post({ domain: c.domain, kind: t, on }))); await reload(); setBusy(""); };
  useEffect(() => { if (focus) document.getElementById(`acc-${focus}`)?.scrollIntoView({ block: "center" }); }, [focus]);
  if (!rows.length && !finding.length) return null;
  return <div className="acc">
    <div className="acc-wrap"><table className="acc-grid">
      <thead><tr>
        <th className="acc-co">Competitor</th>
        {COLS.map((col) => <th key={col.key}>
          <span className="acc-h">{col.logo}{col.label}</span>
          <label className="acc-track" title={`Track ${col.label.toLowerCase()} for every competitor`}>
            <input type="checkbox" checked={allOn(col.track)} disabled={busy === col.track || !live.length} onChange={() => void tickCol(col.track)} />Track</label>
        </th>)}
      </tr></thead>
      <tbody>{rows.map((c, i) => <tr key={c.domain} id={`acc-${c.domain}`} className={`${c.paused ? "off" : ""}${focus === c.domain ? " focus" : ""}${rows.length > 2 && i >= rows.length - 2 ? " up" : ""}`}>
        <th scope="row" className="acc-co">
          <span className="acc-name"><Favicon domain={c.domain} size={18} /><span className="col" style={{ gap: 0, minWidth: 0 }}><Link href={`/competitors/${c.domain}`} className="lnk">{nameFor(c)}</Link><span className="tiny dim">{c.domain}{c.paused ? " · paused" : ""}</span></span></span>
          {rm === c.domain
            ? <span className="acc-tools tiny">Remove {nameFor(c)}? <button className="linkbtn tiny" style={{ color: "var(--er)" }} onClick={() => { act.removeCompetitor(c.domain); setRm(null); setTimeout(() => void reload(), 1500); }}>Remove</button> <button className="linkbtn tiny" onClick={() => setRm(null)}>Cancel</button></span>
            : <span className="acc-tools">
              <button className="btn ghost small" title={c.paused ? "Resume tracking" : "Pause tracking"} aria-label={c.paused ? "Resume tracking" : "Pause tracking"} onClick={() => { act.toggleCompetitor(c.domain); setTimeout(() => void reload(), 1500); }}><Icon name={c.paused ? "play" : "pause"} size={12} /></button>
              <button className="btn ghost small" title="Remove" aria-label={`Remove ${c.domain}`} onClick={() => setRm(c.domain)}><Icon name="trash" size={12} /></button>
            </span>}
        </th>
        {COLS.map((col) => { const f = found(c, col); const isOpen = open?.d === c.domain && open.col === col.key; return <td key={col.key} className="acc-td">
          <button className={`acc-cell${f.ok ? " ok" : ""}${c.track[col.track] && !c.paused ? "" : " untracked"}`} aria-expanded={isOpen}
            aria-label={`${col.label} for ${nameFor(c)}: ${f.ok ? "found" : "not found"}`} onClick={() => setOpen(isOpen ? null : { d: c.domain, col: col.key })}>
            {f.ok ? <Icon name="check2" size={13} /> : null}</button>
          {f.short && <span className="tiny dim acc-n">{f.short}</span>}
          {isOpen && <Pop c={c} col={col} ok={f.ok} reload={reload} onClose={() => setOpen(null)} />}
        </td>; })}
      </tr>)}
      {/* Just added, not saved on the server yet: shown at once, filled in when it arrives. */}
      {finding.map((d) => <tr key={`finding-${d}`} id={`acc-${d}`}>
        <th scope="row" className="acc-co"><span className="acc-name"><Favicon domain={d} size={18} /><span className="col" style={{ gap: 0, minWidth: 0 }}><b>{d}</b><span className="tiny dim">{d}</span></span></span></th>
        <td colSpan={COLS.length} className="acc-td"><span className="row tiny dim" style={{ gap: 6 }}><span className="spin" />Finding…</span></td>
      </tr>)}</tbody>
    </table></div>
    <span className="tiny dim acc-key"><i className="acc-cell ok"><Icon name="check2" size={10} /></i> found <i className="acc-cell" /> not found · click any one to see it or add it · grey = not tracked</span>
  </div>;
}

/** The popover under a cell: what we matched (with Change) or "We didn't find … Add it now". */
function Pop({ c, col, ok, reload, onClose }: { c: Comp; col: Col; ok: boolean; reload: () => Promise<void>; onClose: () => void }) {
  const ref = useRef<HTMLDivElement>(null);
  const [edit, setEdit] = useState(false); const [v, setV] = useState(""); const [busy, setBusy] = useState(false); const [err, setErr] = useState("");
  const [cur, setCur] = useState(c);
  useEffect(() => {
    const out = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node) && !(e.target as HTMLElement).closest?.(".acc-cell")) onClose(); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    document.addEventListener("mousedown", out); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", out); document.removeEventListener("keydown", esc); };
  }, [onClose]);
  const save = async () => { if (!col.paste || !v.trim()) return; setBusy(true); setErr(""); const r = await post({ domain: c.domain, source: col.paste, link: v }); setBusy(false); if (!r.ok) { setErr(r.error); return; } await reload(); onClose(); };
  const s = cur.show; const name = nameFor(cur);
  const Out = ({ href, children }: { href: string; children: React.ReactNode }) => <a className="trk-out" href={href} target="_blank" rel="noreferrer">{children}<Icon name="out" size={11} /></a>;
  const rows: [string, React.ReactNode][] = [];
  if (ok) {
    if (col.key === "website") { rows.push(["Site", <Out key="h" href={s.changes.home}>{cur.domain}</Out>]); if (s.changes.pricing) rows.push(["Pricing", <Out key="p" href={s.changes.pricing}>{host(s.changes.pricing).replace(cur.domain, "") || "/"}</Out>]); if (s.changes.checkedAt) rows.push(["Last check", when(s.changes.checkedAt)]); }
    if (col.key === "linkedin") { rows.push(["Page", <Out key="l" href={s.linkedin.url!}>{host(s.linkedin.url!).replace("linkedin.com/company/", "in/")}</Out>]); if (s.linkedin.followers) rows.push(["Followers", s.linkedin.followers.toLocaleString("en-US")]); rows.push(["Set by", s.linkedin.set ? "You" : "Found by us"]); }
    if (col.key === "li_ads" || col.key === "g_ads" || col.key === "meta_ads" || col.key === "tt_ads") {
      const w = s[col.key]!;
      rows.push(["Account", col.key === "meta_ads" && w.page ? <Out key="m" href={w.page}>{w.name ?? host(w.page).replace("facebook.com/", "")}</Out> : <b key="n">{w.name ?? w.id}</b>]);
      rows.push(["Ads running", w.n == null ? <span key="u" className="dim">Not checked yet</span> : <a key="a" href={w.link} target="_blank" rel="noreferrer">{w.n.toLocaleString("en-US")}</a>]);
      rows.push(["Set by", w.set ? "You" : "Found by us"]);
    }
    if (cur.lookedAt && col.key !== "website" && col.key !== "people") rows.push(["Last check", when(cur.lookedAt)]);
  }
  return <div ref={ref} className="acc-pop" role="dialog" aria-label={`${col.label} for ${name}`}>
    <div className="row" style={{ gap: 8 }}>{col.logo}<b className="small">{col.label}</b><span className="grow" /><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={12} /></button></div>
    {col.key === "people"
      ? <People c={cur} finding={false} onChanged={(n) => { setCur({ ...cur, ...n }); void reload(); }} />
      : ok && !edit ? <>
        <dl className="acc-dl">{rows.map(([l, val]) => <div key={l}><dt className="tiny dim">{l}</dt><dd className="small">{val}</dd></div>)}</dl>
        {col.paste && <button className="linkbtn small" onClick={() => setEdit(true)}><Icon name="pen" size={11} /> Not them? Change</button>}
      </> : !edit ? <>
        <span className="small">We didn&apos;t find {name} on {col.on}.</span>
        {col.paste && <span className="small">Already know their {col.what}? <button className="linkbtn small" onClick={() => setEdit(true)}>Add it now</button></span>}
      </> : null}
    {edit && col.paste && <div className="col" style={{ gap: 6 }}>
      <span className="tiny dim">Paste their {col.what}</span>
      <div className="row" style={{ gap: 6 }}>
        <input className="input" autoFocus placeholder={col.hint} aria-label={`${col.label} link for ${cur.domain}`} value={v} onChange={(e) => { setV(e.target.value); setErr(""); }} onKeyDown={(e) => { if (e.key === "Enter") void save(); }} style={{ flex: 1, minWidth: 0 }} />
        <button className="btn primary small" disabled={!v.trim() || busy} onClick={() => void save()}>{busy ? "Checking…" : "Save"}</button>
      </div>
      {col.key === "linkedin" || col.key === "li_ads" ? <span className="tiny dim">Sets both their LinkedIn page and LinkedIn ads.</span> : null}
      {err && <span className="tiny" style={{ color: "var(--er)" }}>{err}</span>}
    </div>}
  </div>;
}
