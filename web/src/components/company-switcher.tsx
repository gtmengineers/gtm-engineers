"use client";
// The company switcher: the company name at the top of the sidebar. For someone in more than one company it opens a
// short list; picking one switches the whole app to that company.
// A company not set up yet opens its setup (/start), which has no sidebar, so the setup screens carry the same list
// (SetupCompanySwitch) to switch back.
import Link from "next/link";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import { Mark } from "@/components/tool-logo";
import { Icon } from "@/components/icons";
import { isLive } from "@/lib/mode";
import { track } from "@/lib/analytics";
import { flushState, stopSaving } from "@/lib/state-sync";

type Co = { id: string; name: string };
type List = { current: string; companies: Co[] };
// The browser's cached copy of each store (lib/store, lib/gtm, lib/swipe): cleared on switch, so one company's data is
// never saved into the other's.
const CACHES = ["seo-live-v1", "gtm-agents-live-v1", "gtm-swipe-live-v1"];
export function clearCompanyCaches() { for (const k of CACHES) try { localStorage.removeItem(k); } catch { /* private window */ } }

/** The company's own logo (uploaded on Brand, else read from the site) instead of ours, when there is one. */
function CoMark({ logo }: { logo?: string | null }) {
  const [bad, setBad] = useState(false);
  return logo && !bad ? <span className="sxcologo" style={{ width: 26, height: 26, borderRadius: 6, overflow: "hidden", display: "inline-flex", alignItems: "center", justifyContent: "center", background: "var(--card, #fff)", border: "1px solid var(--n150)", flex: "none" }}>
    <img src={logo} alt="" referrerPolicy="no-referrer" onError={() => setBad(true)} style={{ maxWidth: "100%", maxHeight: "100%", objectFit: "contain" }} /></span> : <Mark size={26} />;
}

/** The companies this person is in (live only; null until loaded, and always null in demo). */
function useCompanies(): List | null {
  const [list, setList] = useState<List | null>(null);
  useEffect(() => { if (isLive()) fetch("/api/access/companies", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => j && setList(j)).catch(() => {}); }, []);
  return list;
}

/** Switch the whole app to company `id`: save what's pending for this company first, stop saving (so nothing of this
 *  company's lands in the other one while the page unloads), set the pick, clear the browser's copy, open Home. A company
 *  not set up yet goes on from Home to its setup. */
async function switchTo(id: string): Promise<boolean> {
  await flushState();
  const r = await fetch("/api/access/companies", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ id }) });
  if (!r.ok) return false;
  stopSaving();
  track("company_switched");
  clearCompanyCaches();
  location.assign("/home");
  return true;
}

/** Open/close and the one being switched to: shared by the sidebar and the setup screens. */
function useSwitch(list: List | null) {
  const [open, setOpen] = useState(false); const [busy, setBusy] = useState("");
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("mousedown", close); document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", close); document.removeEventListener("keydown", esc); };
  }, [open]);
  const pick = async (c: Co) => {
    if (!list || c.id === list.current) { setOpen(false); return; }
    setBusy(c.id);
    if (!(await switchTo(c.id))) setBusy("");
  };
  return { open, setOpen, busy, ref, pick };
}

function Menu({ list, busy, onPick, style }: { list: List; busy: string; onPick: (c: Co) => void; style?: CSSProperties }) {
  return (
    <div className="sxcomenu" role="menu" style={style}>
      <span className="tiny dim" style={{ padding: "4px 10px" }}>Your companies</span>
      {list.companies.map((c) => (
        <button key={c.id} type="button" role="menuitemradio" aria-checked={c.id === list.current} className={c.id === list.current ? "on" : ""} disabled={!!busy} onClick={() => onPick(c)}>
          <span className="grow">{c.name || "New company"}</span>{busy === c.id ? <span className="spin" /> : c.id === list.current ? <Icon name="check2" size={14} /> : null}
        </button>))}
    </div>
  );
}

export function CompanySwitcher({ name, logo }: { name: string; logo?: string | null }) {
  const list = useCompanies();
  const { open, setOpen, busy, ref, pick } = useSwitch(list);
  if (!list || list.companies.length < 2) return <Link href="/home" className="sxbrand"><CoMark logo={logo} /><span className="grow" style={{ minWidth: 0 }}>{name}</span></Link>;
  return (
    <div className="sxco" ref={ref}>
      <button type="button" className="sxbrand" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)} title="Switch company">
        <CoMark logo={logo} /><span className="grow" style={{ minWidth: 0, textAlign: "left" }}>{name}</span><Icon name="updown" size={14} />
      </button>
      {open && <Menu list={list} busy={busy} onPick={(c) => void pick(c)} />}
    </div>
  );
}

/** The setup screens (/start) have no sidebar, so someone in more than one company switches here. Nothing for someone in
 *  one company. */
export function SetupCompanySwitch() {
  const list = useCompanies();
  const { open, setOpen, busy, ref, pick } = useSwitch(list);
  if (!list || list.companies.length < 2) return null;
  const here = list.companies.find((c) => c.id === list.current)?.name;
  return (
    <div className="sxco" ref={ref} style={{ flex: "none" }}>
      <button type="button" className="btn ghost small" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)} title={here ? `Setting up ${here}` : "Switch company"}>
        Switch company<Icon name="updown" size={14} />
      </button>
      {open && <Menu list={list} busy={busy} onPick={(c) => void pick(c)} style={{ top: "calc(100% + 4px)", left: "auto", right: 0, minWidth: 220 }} />}
    </div>
  );
}
