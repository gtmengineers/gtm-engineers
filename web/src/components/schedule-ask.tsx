"use client";
// Asks before turning a schedule on (schedules start off). Only offers schedules that have something to work on (never
// one that's Waiting), as one quiet line each: "Check rankings for your 6 pages every Monday? · 1 credit a week · Turn on".
// Once on: "… is on · Change when".
import Link from "next/link";
import { useEffect, useState } from "react";
import { isLive, walletOn } from "@/lib/mode";
import { canonTz, describeCadence, localTz, tzLabel, validCad, WhenFields, type Cadence, type Every } from "@/components/schedules";
import { useCredits } from "@/components/credits";
import { cents } from "@/lib/money";

export type AskCard = Card;
type Card = { key: string; title: string; kind: "timed" | "rule"; enabled: boolean; applies: boolean; covers: string; describe: string; cadence: Cadence; every?: Every[]; credits: number; locked: boolean; maxPerMonth: number | null };

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const NTH = ["", "first", "second", "third", "fourth"];
const plural = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;
/** "every Monday", "every other Monday", "on the first Monday of each month". */
function often(c: Cadence) {
  const day = DAYS[c.weekday ?? 1];
  if (c.every === "night") return "every day";
  if (c.every === "2xweek") return `every ${day} and ${DAYS[((c.weekday ?? 1) + 3) % 7]}`;
  if (c.every === "week") return `every ${day}`;
  if (c.every === "2weeks") return `every other ${day}`;
  return `on the ${NTH[c.nth ?? 1]} ${day} of ${c.every === "3months" ? "every 3rd month" : "each month"}`;
}
/** The cost for the period it runs in, in dollars; nothing when it's free. */
export function cost(c: Card) {
  const k = Number(c.credits); if (!(k > 0)) return "";
  if (c.kind === "rule") return `${cents(k)} each`;
  if (c.cadence.every === "night") return `${cents(k * 30)} a month`;
  if (c.cadence.every === "2xweek") return `${cents(k * 2)} a week`;
  const per = c.cadence.every === "week" ? " a week" : c.cadence.every === "month" ? " a month" : c.cadence.every === "2weeks" ? " every 2 weeks" : " a run";
  return `${cents(k)}${per}`;
}
/** The question, with the real count from what it covers. */
export function ask(c: Card) {
  const k = Number(c.covers.match(/^\d+/)?.[0] ?? 0); const when = often(c.cadence);
  switch (c.key) {
    case "search.rank_check": return `Check rankings for ${k === 1 ? "your page" : `your ${plural(k, "page")}`} ${when}?`;
    case "search.ai_check": return `Ask AI assistants ${k === 1 ? "your question" : `your ${plural(k, "question")}`} ${when}?`;
    case "search.competitor_refresh": return `Refresh competitor data ${when}?`;
    case "search.new_fill": return `Read a competitor you add, checking ${when}?`;
    case "search.triggered": return `Re-read a competitor when it moves above you, up to ${c.maxPerMonth ?? 5} a month?`;
    case "competitors.watch_daily": return `Check competitors for changes ${when}?`;   // shown on Activity; Competitors has its own picker
    case "workspace.site_reread": return `Re-read your website for changes ${when}?`;
    default: return `${c.title}, ${when}?`;
  }
}

/** How many times a schedule runs in a month. */
const RUNS: Record<string, number> = { night: 30, "2xweek": 8.7, week: 4.33, "2weeks": 2.17, month: 1, "3months": 1 / 3 };
/** "about $0.10 a week · $0.43 a month" (timed) or "$0.12 each, up to 5 a month" (rules); "" when free. */
export function costLine(c: Card) {
  const k = Number(c.credits); if (!(k > 0)) return "";
  if (c.kind === "rule") return `${cents(k)} each time, up to ${c.maxPerMonth ?? 5} a month (at most ${cents(k * (c.maxPerMonth ?? 5))})`;
  const month = k * (RUNS[c.cadence.every] ?? 1);
  return c.cadence.every === "month" || c.cadence.every === "3months" ? `about ${cents(c.cadence.every === "3months" ? k : month)} ${c.cadence.every === "3months" ? "every 3 months" : "a month"}`
    : `about ${cents(month / 4.33)} a week · ${cents(month)} a month`;
}

/** Schedules. One section headed Schedules: each line
 *  a switch, when it runs (click to change) and its cost a week and a month. Switching on asks first, with the cost;
 *  switching off is immediate. `all`: also show schedules already on (Competitors shows its whole set). */
export function ScheduleAsk({ keys, title = "Schedules", all = false }: { keys: string[]; title?: string; all?: boolean }) {
  const [cards, setCards] = useState<Card[] | null>(null); const [busy, setBusy] = useState(""); const [tz, setTz] = useState<string | null>(null);
  const [turned, setTurned] = useState<string[]>([]);
  const [editing, setEditing] = useState(""); const [cad, setCad] = useState<Cadence | null>(null); const [zoneEdit, setZoneEdit] = useState("");
  const [asking, setAsking] = useState("");   // the schedule waiting for "Turn on"
  const me = useCredits(); const perSite = (me?.prices?.["search.competitor_research"] ?? 0) + (me?.prices?.["social.competitor_research"] ?? 0);
  const load = () => fetch("/api/schedules", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((d) => { if (d) { setCards(d.cards); setTz(d.tz ?? null); } }).catch(() => {});
  useEffect(() => { if (isLive()) load(); const f = () => load(); addEventListener("gtm:track-changed", f); return () => removeEventListener("gtm:track-changed", f); }, []);
  // Ad checks with no competitor switched on for them have nothing to run: left out until one is.
  const empty = (c: Card) => /^competitors\.ads_/.test(c.key) && !c.enabled && !(Number(c.credits) > 0);
  const list = (cards ?? []).filter((c) => keys.includes(c.key) && c.applies && !empty(c) && (all || turned.includes(c.key) || (!c.enabled && !c.locked))).sort((a, b) => keys.indexOf(a.key) - keys.indexOf(b.key));
  if (!list.length) return null;
  const zone = canonTz(tz) || localTz() || "America/New_York";
  const post = async (key: string, body: Record<string, unknown>) => {
    setBusy(key);
    const r = await fetch("/api/schedules", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ key, ...body }) }).catch(() => null);
    if (r?.ok) { setTurned((t) => [...t, key]); setEditing(""); setAsking(""); }
    await load(); setBusy("");
  };
  const turnOn = (c: Card) => post(c.key, { enabled: true, ...(editing === c.key && cad ? { cadence: cad, tz: zoneEdit || zone } : tz ? {} : { tz: localTz() }) });
  const edit = (c: Card) => { if (editing === c.key) { setEditing(""); return; } setEditing(c.key); setCad({ ...c.cadence }); setZoneEdit(zone); };
  const n = list.filter((c) => c.enabled).length;
  return (
    <section className="schedask-q" id="schedules" role="region" aria-label={title}>
      <div className="schedask-head"><b>Schedules</b><span className="tiny dim">{n ? `${n} on · ` : ""}{walletOn() ? "These run on their own and are paid from your wallet. Switch any off here." : "These run on their own and are billed to your own accounts. Switch any off here."}</span>
        <span className="grow" /><Link className="tiny" href="/activity#schedules">All schedules</Link></div>
      {list.map((c) => {
        const hover = `${c.kind === "rule" ? "" : `${describeCadence(c.cadence)} · ${tzLabel(zone)} · `}${c.covers}`;
        const price = c.key === "search.new_fill" ? (perSite > 0 ? `about ${cents(perSite)} a competitor, once` : "") : costLine(c);
        const when = c.kind === "rule" ? null : often(c.cadence);
        const canSet = c.kind === "timed" && !c.locked;
        return (
          <div key={c.key} className={`schedask-row${c.enabled ? " on" : ""}`}>
            <div className="schedask-l small">
              <label className="sched-sw" title={c.locked ? "Set by your GTM Engineers team" : c.enabled ? "Switch off" : "Switch on"}>
                <input type="checkbox" role="switch" aria-label={`${c.title}: ${c.enabled ? "on" : "off"}`} checked={c.enabled || asking === c.key} disabled={c.locked || busy === c.key}
                  onChange={(e) => { if (e.target.checked) setAsking(c.key); else if (asking === c.key) setAsking(""); else void post(c.key, { enabled: false }); }} /></label>
              <span className="schedask-t" title={hover}><b>{c.title}</b>{when && <> · {canSet ? <button type="button" className="linkbtn schedask-when" title="Change when" onClick={() => edit(c)}>{when}</button> : when}</>}{c.kind === "rule" && <> · when a competitor moves above you</>}
                {price && <span className="dim"> · {price}</span>}</span>
              <span className={`schedask-state${c.enabled ? " on" : ""}`}>{c.locked ? "Set by your team" : c.enabled ? "On" : "Off"}</span>
            </div>
            {editing === c.key && cad && <div className="schedask-edit">
              <WhenFields cad={cad} setCad={setCad} every={c.every ?? []} tz={zoneEdit || zone} setTz={setZoneEdit} />
              <div className="row" style={{ gap: 8 }}>
                {c.enabled ? <button type="button" className="btn primary small" disabled={busy === c.key || !validCad(cad, c.every ?? [])} onClick={() => void post(c.key, { cadence: cad, tz: zoneEdit || zone })}>Save</button>
                  : <button type="button" className="btn small" onClick={() => setEditing("")}>Done</button>}
                {c.enabled && <button type="button" className="btn ghost small" onClick={() => setEditing("")}>Cancel</button>}
              </div>
            </div>}
            {asking === c.key && <div className="schedask-confirm" role="alertdialog" aria-label={`Turn on ${c.title}?`}>
              <b className="small">Turn on an automatic schedule?</b>
              <span className="small">“{c.title}” runs on its own {c.kind === "rule" ? "whenever a competitor moves above you" : (() => { const k = editing === c.key && cad ? cad : c.cadence; const at = describeCadence(k).match(/ at (.+)$/)?.[1]; return `${often(k)}${at ? ` at ${at}` : ""}, ${tzLabel(zoneEdit || zone)},`; })()} and costs <b>{price || "nothing"}</b>, paid from your wallet.</span>
              <span className="tiny dim">{c.covers}. Switch it off here any time.</span>
              <div className="row" style={{ gap: 8 }}>
                <button type="button" className="btn primary small" disabled={busy === c.key} onClick={() => void turnOn(c)}>{busy === c.key ? "Turning on…" : "Turn on"}</button>
                {canSet && editing !== c.key && <button type="button" className="btn small" onClick={() => edit(c)}>Change when</button>}
                <button type="button" className="btn ghost small" onClick={() => { setAsking(""); setEditing(""); }}>Cancel</button>
              </div>
            </div>}
          </div>
        );
      })}
    </section>
  );
}
