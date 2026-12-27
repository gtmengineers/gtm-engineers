"use client";
// Preview as: what a company, an audience or anyone else sees, on desktop and phone, with the version that applies and
// why (resolve()), what's missing and where to fix it, and ‹ › to step through companies. Everything renders from the
// page model loaded once; switching costs no request.
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon } from "@/components/icons";
import { ErrorLine } from "@/components/ui";
import { addressOf, keyOf, missingOf, pickerEntries, renderInput, resolveFor, seesLine, targetOf, type PageModel, type PickEntry, type Target } from "@/lib/lp-gallery";
import { LpCanvas } from "./paint";
import { copy, Crumb, IBoth, IDesk, IExt, ILeft, ILock, IPhone, IRight, Letter, Logo, useModel } from "./common";

type Device = "desk" | "phone" | "both";

export function PreviewAs({ id }: { id: string }) {
  const { v, err, reload } = useModel(id);
  return (
    <div className="lpx pvx">
      {err && !v && <ErrorLine onRetry={reload}>{err}</ErrorLine>}
      {!v && !err && <div className="why" style={{ padding: 24 }}><span className="spin" />Loading the page…</div>}
      {v && <Screen m={v} />}
    </div>
  );
}

function Screen({ m }: { m: PageModel }) {
  const sp = useSearchParams();
  const entries = useMemo(() => pickerEntries(m), [m]);
  const withPage = useMemo(() => new Set(m.versions.map((x) => x.accountId)), [m]);
  // ‹ › walk the companies that have a page (else every company).
  const ring = useMemo(() => { const cs = entries.filter((e) => e.t.kind === "company"); const p = cs.filter((e) => withPage.has((e.t as { id: string }).id)); return p.length ? p : cs; }, [entries, withPage]);
  const first = targetOf(sp.get("as")) ?? ring[0]?.t ?? { kind: "base" as const };
  const [t, setT] = useState<Target>(first);
  const [dev, setDev] = useState<Device>(() => (typeof window !== "undefined" && window.innerWidth < 900 ? "phone" : "both"));
  const [note, setNote] = useState("");
  const key = keyOf(t);
  const cur = entries.find((e) => e.key === key) ?? entries[entries.length - 1]!;
  const r = useMemo(() => resolveFor(m, t), [m, t]);
  const input = useMemo(() => renderInput(m, r), [m, r]);
  const sees = seesLine(m, r);
  const miss = missingOf(m, r, t);
  const url = addressOf(m, t);
  const live = m.page.status === "live";

  const go = useCallback((nt: Target) => { setT(nt); setNote(""); try { const u = new URL(window.location.href); u.searchParams.set("as", keyOf(nt)); window.history.replaceState(null, "", u); } catch { /* fine */ } }, []);
  const step = useCallback((d: number) => { if (!ring.length) return; const i = ring.findIndex((e) => e.key === keyOf(t)); go(ring[(i + d + ring.length) % ring.length]!.t); }, [ring, t, go]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => { const tag = (e.target as HTMLElement)?.tagName; if (tag === "INPUT" || tag === "TEXTAREA") return; if (e.key === "ArrowLeft") step(-1); if (e.key === "ArrowRight") step(1); };
    addEventListener("keydown", k); return () => removeEventListener("keydown", k);
  }, [step]);
  // The row of companies around the current one.
  const i0 = Math.max(0, ring.findIndex((e) => e.key === key));
  const around = ring.length <= 6 ? ring : Array.from({ length: 6 }, (_, k) => ring[(i0 - 2 + k + ring.length) % ring.length]!);
  const preview = `/api/abm/lp/pages/${m.page.id}/preview${t.kind === "company" ? `?account=${encodeURIComponent(t.id)}` : ""}`;

  return (
    <>
      <Crumb m={m} here="preview" dark />
      <div className="pvbar">
        <Picker cur={cur} entries={entries} onPick={go} />
        <span className="why" title={r.why}><Letter c={sees.chip} small /><span className="wt">{sees.text}{r.kind !== "base" && <span style={{ color: "#8c8ca0" }}> · {r.why.replace(/^Company page for [^·]+· ?/, "").replace(/^on the [^(]+\((.*)\)$/, "$1")}</span>}</span></span>
        {miss.map((x) => <span key={x.text} className="missing">{x.text}<Link href={x.fix}>{x.label}</Link></span>)}
        <span className="sp" />
        <span className="seg" role="tablist" aria-label="Device">
          <button className={dev === "desk" ? "on" : ""} onClick={() => setDev("desk")} title="Desktop" aria-label="Desktop"><IDesk s={14} /></button>
          <button className={dev === "phone" ? "on" : ""} onClick={() => setDev("phone")} title="Phone" aria-label="Phone"><IPhone s={14} /></button>
          <button className={dev === "both" ? "on" : ""} onClick={() => setDev("both")} title="Both" aria-label="Both"><IBoth s={14} />Both</button>
        </span>
        <button className="dbtn" onClick={() => { copy(url); setNote("Link copied"); }} title={url}><Icon name="link" size={14} />{note || "Copy link"}</button>
        {live ? <a className="dbtn" href={url} target="_blank" rel="noreferrer"><IExt s={14} />Open live</a>
          : <a className="dbtn" href={preview} target="_blank" rel="noreferrer" title="Not live yet: opens a private preview"><IExt s={14} />Open preview</a>}
      </div>
      {ring.length > 1 && <div className="pvlist">
        <button className="arrow" onClick={() => step(-1)} aria-label="Previous company" title="Previous (←)"><ILeft s={14} /></button>
        {around.map((e) => <button key={e.key} className={e.key === key ? "on" : ""} onClick={() => go(e.t)}><Logo name={e.name} src={e.logo} small />{e.name}</button>)}
        <button className="arrow" onClick={() => step(1)} aria-label="Next company" title="Next (→)"><IRight s={14} /></button>
      </div>}
      <Devices dev={dev} input={input} url={url} name={cur.name} />
    </>
  );
}

/** The browser frame (with the real address) and the phone frame, scrolled together in "Both". */
function Devices({ dev, input, url, name }: { dev: Device; input: ReturnType<typeof renderInput>; url: string; name: string }) {
  const desk = useRef<HTMLDivElement>(null), phone = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (dev !== "both") return;
    const a = desk.current, b = phone.current; if (!a || !b) return;
    let lock = false;
    const sync = (from: HTMLElement, to: HTMLElement) => () => {
      if (lock) return; lock = true;
      const k = from.scrollTop / Math.max(1, from.scrollHeight - from.clientHeight);
      to.scrollTop = k * (to.scrollHeight - to.clientHeight);
      requestAnimationFrame(() => { lock = false; });
    };
    const fa = sync(a, b), fb = sync(b, a);
    a.addEventListener("scroll", fa, { passive: true }); b.addEventListener("scroll", fb, { passive: true });
    return () => { a.removeEventListener("scroll", fa); b.removeEventListener("scroll", fb); };
  }, [dev]);
  // A new company starts at the top.
  useEffect(() => { desk.current?.scrollTo(0, 0); phone.current?.scrollTo(0, 0); }, [input]);
  return (
    <div className="devices">
      {dev !== "phone" && <div className="browser">
        <div className="chrome"><span className="dots"><i /><i /><i /></span><span className="url"><ILock />{url.replace(/^https?:\/\//, "")}</span></div>
        <div className="vp" ref={desk}><LpCanvas input={input} fit="full" label={`${name}: desktop`} /></div>
      </div>}
      {dev !== "desk" && <div className="phone"><div className="vp" ref={phone}><LpCanvas input={input} width={390} fit="full" label={`${name}: phone`} /></div></div>}
    </div>
  );
}

/** "Viewing as ▾": search companies, audiences and "No match (Base)". */
function Picker({ cur, entries, onPick }: { cur: PickEntry; entries: PickEntry[]; onPick: (t: Target) => void }) {
  const [open, setOpen] = useState(false); const [q, setQ] = useState(""); const [hi, setHi] = useState(0);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { if (!open) return; const h = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); }; document.addEventListener("mousedown", h); return () => document.removeEventListener("mousedown", h); }, [open]);
  const ql = q.trim().toLowerCase();
  const hits = entries.filter((e) => !ql || e.name.toLowerCase().includes(ql) || e.sub.toLowerCase().includes(ql)).slice(0, 80);
  const pick = (e: PickEntry) => { onPick(e.t); setOpen(false); setQ(""); };
  const group = (e: PickEntry) => (e.t.kind === "company" ? "Companies" : e.t.kind === "audience" ? "Audiences" : "Everyone else");
  return (
    <div ref={ref} style={{ position: "relative" }}>
      <button className="as" onClick={() => { setOpen(!open); setHi(0); }} aria-haspopup="listbox" aria-expanded={open}>
        Viewing as {cur.t.kind === "company" ? <Logo name={cur.name} src={cur.logo} small /> : <Letter c={cur.chip} small />}<b>{cur.name}</b><Icon name="chevron" size={13} /></button>
      {open && <div className="picker" role="listbox">
        <input autoFocus value={q} onChange={(e) => { setQ(e.target.value); setHi(0); }} placeholder="Find a company or audience" aria-label="Find a company or audience"
          onKeyDown={(e) => { if (e.key === "ArrowDown") { e.preventDefault(); setHi(Math.min(hi + 1, hits.length - 1)); } if (e.key === "ArrowUp") { e.preventDefault(); setHi(Math.max(hi - 1, 0)); } if (e.key === "Enter" && hits[hi]) pick(hits[hi]!); if (e.key === "Escape") setOpen(false); }} />
        <div className="lst2">
          {hits.map((e, i) => <div key={e.key}>
            {(i === 0 || group(hits[i - 1]!) !== group(e)) && <div className="grp">{group(e)}</div>}
            <button role="option" aria-selected={e.key === cur.key} className={i === hi || e.key === cur.key ? "on" : ""} onMouseEnter={() => setHi(i)} onClick={() => pick(e)}>
              {e.t.kind === "company" ? <Logo name={e.name} src={e.logo} small /> : <Letter c={e.chip} small />}
              <span style={{ minWidth: 0 }}>{e.name}<small>{e.sub}</small></span>
              <span className="vdot"><i style={{ background: e.chip.color }} />{e.chip.name}</span>
            </button></div>)}
          {!hits.length && <div className="grp" style={{ textTransform: "none" }}>No match</div>}
        </div>
      </div>}
    </div>
  );
}
