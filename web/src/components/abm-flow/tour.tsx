"use client";
import { t, tx, msg } from "@/lib/i18n";
// ABM's first-time tour: a welcome with Start the tour / Skip tour the first time someone lands on ABM
// (after setup, or straight away on the demo), then 3 stops that spotlight the real screen. Back, Next, Skip on each;
// restart from ? › Take the ABM tour. When it ends, Home shows a 3-item checklist until it's done or closed.
// Progress lives in this browser only (localStorage), so every new person gets the tour once.
import { usePathname, useRouter } from "next/navigation";
import { useEffect, useState } from "react";
import { useAbmFlow } from "@/lib/abm-flow-store";
import { SetupChecklist } from "@/components/gtm-ui";

export const TOUR_KEY = "gtm-abm-tour-v1", CHECK_KEY = "gtm-abm-check-v1";
const get = (k: string) => { try { return localStorage.getItem(k); } catch { return null; } };
const put = (k: string, v: string | null) => { try { if (v === null) localStorage.removeItem(k); else localStorage.setItem(k, v); } catch { /* private window */ } };
/** ? › Take the ABM tour. */
export const restartTour = () => { put(TOUR_KEY, null); window.dispatchEvent(new Event("abm-tour")); };

type Stop = { name: string; title: string; text: string; path: (acc?: string) => string; sel: string };
// Three stops about outcomes, not the menu: who's warm, what sales gets, what needs you.
const STOPS: Stop[] = [
  { name: msg("Who's warm"), title: msg("Every account on a stage, and why"), text: msg("Six stages from Target to Won. Each move says why; click a stage to see what to do next."), path: () => "/abm/command", sel: ".abmp .stats" },
  { name: msg("What sales gets"), title: msg("Ready accounts go to the rep"), text: msg("When an account is ready, its rep gets a Slack message with the why. Reps never need to log in."), path: () => "/abm/handoffs", sel: ".abmp .stats" },
  { name: msg("What needs you"), title: msg("Nothing reaches a buyer without your yes"), text: msg("Pages, ads and anything to check, in one list. About 10 minutes a day."), path: () => "/abm", sel: ".abmp .lst" },
];

export function AbmTour() {
  const s = useAbmFlow(); const path = usePathname(); const router = useRouter();
  const [step, setStep] = useState<number | null>(null); // null: nothing; -1: welcome; 0..6: a stop
  const [rect, setRect] = useState<DOMRect | null>(null);
  const acc = s.accounts.find((a) => a.id === "meadowstudio")?.id ?? s.accounts[0]?.id;
  const ready = s.setup.done && s.accounts.length > 0;
  // First visit: the welcome. A tour in progress picks up where it was.
  useEffect(() => {
    const read = () => { const v = get(TOUR_KEY); setStep(v === "done" ? null : v === null ? -1 : Math.min(+v || 0, STOPS.length - 1)); };
    read(); window.addEventListener("abm-tour", read); return () => window.removeEventListener("abm-tour", read);
  }, []);
  const go = (i: number) => { put(TOUR_KEY, String(i)); setStep(i); setRect(null); const to = STOPS[i]!.path(acc); if (path !== to) router.push(to); };
  const end = (checklist: boolean) => { put(TOUR_KEY, "done"); if (checklist && get(CHECK_KEY) === null) put(CHECK_KEY, "show"); setStep(null); setRect(null); window.dispatchEvent(new Event("abm-check")); if (checklist) router.push("/abm"); };
  // Find the spotlit element on the page, and follow it as the page scrolls or settles.
  useEffect(() => {
    if (step === null || step < 0) return; const sel = STOPS[step]!.sel; let scrolled = false;
    const itemText = setInterval(() => { const el = document.querySelector(sel); if (!el) return; if (!scrolled) { el.scrollIntoView({ block: "center" }); scrolled = true; } setRect(el.getBoundingClientRect()); }, 150); // local-only
    return () => clearInterval(itemText);
  }, [step, path]);
  useEffect(() => { if (step === null || step < 0) return; const k = (e: KeyboardEvent) => { if (e.key === "Escape") end(false); }; window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); });
  // The welcome shows on Home as a strip under the title (TourStrip), not a window over the page.
  if (!ready || step === null || step < 0) return null;
  const x = STOPS[step]!; const last = step === STOPS.length - 1;
  const pad = 8; const vw = typeof window !== "undefined" ? window.innerWidth : 1440, vh = typeof window !== "undefined" ? window.innerHeight : 900;
  const r = rect ? { left: rect.left - pad, top: rect.top - pad, width: rect.width + pad * 2, height: Math.min(rect.height + pad * 2, vh - 40) } : null;
  const below = r ? r.top + r.height + 220 < vh : true;
  const tipTop = r ? (below ? r.top + r.height + 14 : Math.max(16, r.top - 200)) : vh / 2 - 100;
  const tipLeft = r ? Math.min(Math.max(16, r.left), vw - 356) : vw / 2 - 170;
  return (
    <>
      {r ? <div className="tour-spot" style={r} /> : <div className="tour-dim" />}
      <div className="tour-tip" role="dialog" aria-label={t("Tour, {value1} of {length}", { value1: step + 1, length: STOPS.length })} style={{ top: tipTop, left: tipLeft }}>
        <span className="small dim">{t("{value} of {length} · {name}", { value: step + 1, length: STOPS.length, name: tx(x.name) })}</span><b>{tx(x.title)}</b><span>{tx(x.text)}</span>
        <div className="ft"><span className="dots">{STOPS.map((_, i) => <i key={i} className={i === step ? "on" : ""} />)}</span>
          <button className="btn ghost small" onClick={() => end(false)}>{t("Skip tour")}</button>
          {step > 0 && <button className="btn ghost small" onClick={() => go(step - 1)}>{t("Back")}</button>}
          <button className="btn primary small" autoFocus onClick={() => (last ? end(true) : go(step + 1))}>{last ? t("Done") : t("Next")}</button></div>
      </div>
    </>
  );
}

/** First visit, on Home: one line under the title instead of a window that hides the page. */
export function TourStrip() {
  const router = useRouter(); const [v, setV] = useState<string | null | undefined>(undefined);
  useEffect(() => { const read = () => setV(get(TOUR_KEY)); read(); window.addEventListener("abm-tour", read); return () => window.removeEventListener("abm-tour", read); }, []);
  if (v !== null) return null;
  const skip = () => { put(TOUR_KEY, "done"); setV("done"); };
  return (
    <div className="abmtourstrip" role="note">
      <span>{t("ABM warms the accounts you agreed with sales, then hands them over.")}</span>
      <button className="linkbtn small" onClick={() => { put(TOUR_KEY, "0"); window.dispatchEvent(new Event("abm-tour")); router.push(STOPS[0]!.path()); }}>{t("Take the 1-minute tour")}</button>
      <button className="abmtourx" aria-label={t("Hide")} title={t("Hide · take it any time from ? › Take the ABM tour")} onClick={skip}>✕</button>
    </div>
  );
}

/** After the tour, on Home: three first things, ticked off as they happen, until done or closed. */
export function FirstSteps() {
  const s = useAbmFlow(); const [show, setShow] = useState(false);
  useEffect(() => { const read = () => setShow(get(CHECK_KEY) === "show"); read(); window.addEventListener("abm-check", read); return () => window.removeEventListener("abm-check", read); }, []);
  const f = s.firstSteps ?? {};
  const items: [boolean, string, string][] = [[!!f.approved, t("Approve your first page or creative"), "/abm"], [!!f.journey, t("Open an account’s Journey"), `/abm/accounts/${s.accounts[0]?.id ?? ""}?tab=journey`], [!!s.weekly.sent, t("Send the weekly notes"), "/abm/weekly"]];
  if (!show || items.every((i) => i[0])) return null;
  return (
    <div style={{ position: "relative" }}>
      <SetupChecklist steps={items.map(([ok, itemText, href]) => ({ label: itemText, done: ok, href }))} />
      <button className="btn ghost small" style={{ position: "absolute", top: 8, right: 8 }} onClick={() => { put(CHECK_KEY, "hidden"); setShow(false); }} aria-label={t("Close")}>✕</button>
    </div>
  );
}
