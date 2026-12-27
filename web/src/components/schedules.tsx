"use client";
// Activity › Schedules: one line per schedule, grouped by agent: name · timing chip (opens Edit) · next run · credits ·
// switch (or Waiting, with why on hover) · ⋯ (Edit, Run now, Skip next, what it covers). Problems show as a tag on the
// line. Below: things scheduled on their own pages (plays, posts, issues), read-only with links.
import Link from "next/link";
import { useEffect, useMemo, useRef, useState } from "react";
import { Drawer } from "@/components/shell";
import { Icon } from "@/components/icons";
import { Glyph } from "@/components/ui";
import { AgentMark } from "@/components/agent-mark";
import { fmtClock, LOCALE } from "@/lib/dates";
import { useStore } from "@/lib/store";
import { isLive } from "@/lib/mode";
import { cents } from "@/lib/money";

export type Every = "night" | "2xweek" | "week" | "2weeks" | "month" | "3months";
export type Cadence = { every: Every; weekday?: number; nth?: number; time: string; tz?: string };
type Card = {
  key: string; agent: string; title: string; kind: "timed" | "rule"; enabled: boolean; locked: boolean; applies: boolean; why?: string; covers: string;
  cadence: Cadence; describe: string; every: Every[]; nextAt: string | null; next3: string[]; credits: number; maxPerMonth: number | null; usedThisMonth?: number;
  skipNext: boolean; last: { at: string | null; status: string | null; note: string | null }; added: boolean;
  more?: { now: number; all: number; upTo: number; credits: number; capUsd: number | null };
};
type Addable = { type: string; agent: string; title: string; desc: string; every: Every[]; dflt: Cadence; fields: ("domain" | "market" | "keywords" | "questions" | "recipients")[] };
type Choices = { competitors: string[]; markets: string[]; mainMarket: string; members: string[] };
type Else = { agent: string; title: string; when: string; href: string; detail: string };
type Data = { tz: string | null; staff: boolean; cards: Card[]; elsewhere: Else[]; addable: Addable[]; choices: Choices };

const AGENT: Record<string, [string, string]> = { search: ["Search & AI", "var(--ag-search)"], social: ["LinkedIn", "var(--ag-social)"], outbound: ["Outbound", "var(--ag-outbound)"], newsletter: ["Newsletter", "var(--ag-newsletter)"], workspace: ["Workspace", "var(--n400)"] };
const EVERY: Record<Every, string> = { night: "Daily", "2xweek": "Twice a week", week: "Weekly", "2weeks": "Every 2 weeks", month: "Monthly", "3months": "Every 3 months" };
const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const DAY_ORDER = [1, 2, 3, 4, 5, 6, 0];   // Monday first
const NTH = ["", "First", "Second", "Third", "Fourth"];
const TIME_RE = /^([01]\d|2[0-3]):[0-5]\d$/;

// ---- Time zones: friendly names, never the raw "Asia/Calcutta" -----------------------------------------------------------
/** Common zones, with the place people know them by and the short name they use. Anything else comes from the search. */
const ZONES: [string, string, string?][] = [
  ["Pacific/Honolulu", "Hawaii", "HST"], ["America/Anchorage", "Alaska", "AKT"], ["America/Los_Angeles", "Los Angeles", "PT"], ["America/Denver", "Denver", "MT"],
  ["America/Phoenix", "Phoenix", "MST"], ["America/Chicago", "Chicago", "CT"], ["America/New_York", "New York", "ET"], ["America/Toronto", "Toronto", "ET"],
  ["America/Mexico_City", "Mexico City"], ["America/Bogota", "Bogotá"], ["America/Sao_Paulo", "São Paulo", "BRT"], ["America/Argentina/Buenos_Aires", "Buenos Aires", "ART"],
  ["UTC", "UTC", "UTC"], ["Europe/London", "UK"], ["Europe/Dublin", "Ireland"], ["Europe/Lisbon", "Portugal"], ["Europe/Paris", "France"], ["Europe/Berlin", "Germany"],
  ["Europe/Amsterdam", "Netherlands"], ["Europe/Madrid", "Spain"], ["Europe/Rome", "Italy"], ["Europe/Zurich", "Switzerland"], ["Europe/Stockholm", "Sweden"],
  ["Europe/Warsaw", "Poland"], ["Europe/Athens", "Greece"], ["Europe/Istanbul", "Turkey", "TRT"], ["Africa/Lagos", "Nigeria", "WAT"], ["Africa/Nairobi", "Kenya", "EAT"],
  ["Africa/Johannesburg", "South Africa", "SAST"], ["Asia/Riyadh", "Saudi Arabia", "AST"], ["Asia/Dubai", "UAE", "GST"], ["Asia/Karachi", "Pakistan", "PKT"],
  ["Asia/Kolkata", "India", "IST"], ["Asia/Kathmandu", "Nepal", "NPT"], ["Asia/Dhaka", "Bangladesh"], ["Asia/Bangkok", "Thailand", "ICT"], ["Asia/Jakarta", "Jakarta", "WIB"],
  ["Asia/Singapore", "Singapore", "SGT"], ["Asia/Kuala_Lumpur", "Malaysia", "MYT"], ["Asia/Manila", "Philippines", "PHT"], ["Asia/Hong_Kong", "Hong Kong", "HKT"],
  ["Asia/Shanghai", "China", "CST"], ["Asia/Tokyo", "Japan", "JST"], ["Asia/Seoul", "Korea", "KST"], ["Australia/Perth", "Perth", "AWST"], ["Australia/Brisbane", "Brisbane", "AEST"],
  ["Australia/Sydney", "Sydney", "AET"], ["Australia/Melbourne", "Melbourne", "AET"], ["Pacific/Auckland", "New Zealand", "NZT"],
];
const ALIAS: Record<string, string> = { "Asia/Calcutta": "Asia/Kolkata", "Asia/Saigon": "Asia/Ho_Chi_Minh", "Europe/Kiev": "Europe/Kyiv", "Asia/Katmandu": "Asia/Kathmandu", "Asia/Rangoon": "Asia/Yangon",
  "America/Buenos_Aires": "America/Argentina/Buenos_Aires", "Etc/UTC": "UTC", "Etc/GMT": "UTC", GMT: "UTC", "Etc/Universal": "UTC", "US/Eastern": "America/New_York", "US/Central": "America/Chicago",
  "US/Mountain": "America/Denver", "US/Pacific": "America/Los_Angeles", "Australia/ACT": "Australia/Sydney", "Australia/NSW": "Australia/Sydney" };
export const canonTz = (tz?: string | null) => (tz ? ALIAS[tz] ?? tz : "");
const validTz = (tz?: string | null) => { try { if (!tz) return false; new Intl.DateTimeFormat("en-US", { timeZone: tz }); return true; } catch { return false; } };
const US_TZ = "America/New_York";
export const localTz = () => { try { return canonTz(Intl.DateTimeFormat().resolvedOptions().timeZone) || undefined; } catch { return undefined; } };
const zoneName = (tz: string, style: Intl.DateTimeFormatOptions["timeZoneName"], locale = "en-US", at = new Date()) => {
  try { return new Intl.DateTimeFormat(locale, { timeZone: tz, timeZoneName: style }).formatToParts(at).find((p) => p.type === "timeZoneName")?.value ?? ""; } catch { return ""; }
};
/** "IST", "ET", "GMT"/"BST", "CET"; else the offset ("GMT+3"). */
export function tzAbbr(tz: string, at = new Date()) {
  const z = canonTz(tz); const known = ZONES.find((x) => x[0] === z)?.[2];
  if (known) return known;
  for (const loc of ["en-US", "en-GB"]) { const v = zoneName(z, "short", loc, at); if (v && !/^(GMT|UTC)[+\u2212-]/.test(v)) return v; }
  return zoneName(z, "shortOffset", "en-US", at) || z;
}
const placeOf = (tz: string) => { const z = canonTz(tz); return ZONES.find((x) => x[0] === z)?.[1] ?? (z.split("/").pop() ?? z).replace(/_/g, " "); };
/** "New York time (ET)", "UK time (GMT)", "India time (IST)". */
export function tzLabel(tz?: string | null) { if (!tz) return "your time zone"; const z = canonTz(tz); return z === "UTC" ? "UTC" : `${placeOf(z)} time (${tzAbbr(z)})`; }

// ---- Times and dates, in the viewer's own format and the schedule's zone ---------------------------------------------
/** "HH:MM" in US style: "9:30 AM" (lib/dates.ts). */
const HM: Intl.DateTimeFormatOptions = { hour: "numeric", minute: "2-digit" };
export const clock = (t: string) => fmtClock(t);
const TIMES = Array.from({ length: 48 }, (_, i) => `${String(Math.floor(i / 2)).padStart(2, "0")}:${i % 2 ? "30" : "00"}`);
/** "Today, 12:30 PM" · "Tomorrow, …" · "Mon, Nov 16, 12:30 PM", in the schedule's zone. */
function when(iso: string, tz?: string | null) {
  const d = new Date(iso), z = tz && validTz(tz) ? tz : undefined;
  const t = new Intl.DateTimeFormat(LOCALE, { ...HM, timeZone: z }).format(d);
  const day = (x: Date) => new Intl.DateTimeFormat("en-CA", { year: "numeric", month: "2-digit", day: "2-digit", timeZone: z }).format(x);
  const diff = Math.round((Date.parse(day(d)) - Date.parse(day(new Date()))) / 864e5);
  if (diff === 0) return `Today, ${t}`; if (diff === 1) return `Tomorrow, ${t}`; if (diff === -1) return `Yesterday, ${t}`;
  const far = Math.abs(diff) > 300;   // the year only when it isn't obvious
  return `${new Intl.DateTimeFormat(LOCALE, { weekday: "short", day: "numeric", month: "short", year: far ? "numeric" : undefined, timeZone: z }).format(d)}, ${t}`;
}
/** "Every Monday at 12:30 PM", "First Monday of every month at 10:30 AM". */
export function describeCadence(c: Cadence) {
  const day = DAYS[c.weekday ?? 1], at = clock(c.time);
  if (c.every === "night") return `Every day at ${at}`;
  if (c.every === "2xweek") return `Every ${day} and ${DAYS[((c.weekday ?? 1) + 3) % 7]} at ${at}`;
  if (c.every === "week") return `Every ${day} at ${at}`;
  if (c.every === "2weeks") return `Every other ${day} at ${at}`;
  return `${NTH[c.nth ?? 1]} ${day} of ${c.every === "3months" ? "every 3rd month" : "every month"} at ${at}`;
}

// ---- Next runs (mirrors pipeline/schedules/engine.ts › nextAt, in the chosen zone) -------------------------------------
function offsetMin(tz: string, at: Date): number {
  const s = zoneName(tz, "longOffset", "en-US", at) || "GMT";
  const m = s.match(/GMT([+-])(\d{1,2}):?(\d{2})?/); if (!m) return 0;
  return (m[1] === "-" ? -1 : 1) * (Number(m[2]) * 60 + Number(m[3] ?? 0));
}
function localParts(tz: string, at: Date) { const t = new Date(at.getTime() + offsetMin(tz, at) * 60_000); return { y: t.getUTCFullYear(), m: t.getUTCMonth(), d: t.getUTCDate(), wd: t.getUTCDay() }; }
function atLocal(tz: string, y: number, m: number, d: number, time: string) { const [hh, mm] = time.split(":").map(Number); const g = Date.UTC(y, m, d, hh ?? 0, mm ?? 0); return new Date(g - offsetMin(tz, new Date(g)) * 60_000); }
function nextAt(c: Cadence, tz: string, after: Date, last?: Date | null): Date {
  const p = localParts(tz, after);
  if (c.every === "night") { for (let i = 0; i < 3; i++) { const t = atLocal(tz, p.y, p.m, p.d + i, c.time); if (t > after) return t; } }
  if (c.every === "week" || c.every === "2weeks" || c.every === "2xweek") {
    const wd = c.weekday ?? 1, wd2 = c.every === "2xweek" ? (wd + 3) % 7 : wd;
    for (let i = 0; i < 22; i++) {
      const t = atLocal(tz, p.y, p.m, p.d + i, c.time);
      const at = localParts(tz, t).wd;
      if ((at !== wd && at !== wd2) || t <= after) continue;
      if (c.every === "2weeks" && last && t.getTime() - last.getTime() < 13 * 864e5) continue;
      return t;
    }
  }
  const wd = c.weekday ?? 1, nth = c.nth ?? 1, step = c.every === "3months" ? 3 : 1;
  for (let k = 0; k < 15; k++) {
    const first = new Date(Date.UTC(p.y, p.m + k, 1));
    const t = atLocal(tz, first.getUTCFullYear(), first.getUTCMonth(), 1 + ((wd - first.getUTCDay() + 7) % 7) + (nth - 1) * 7, c.time);
    if (t <= after) continue;
    if (step > 1 && last && t.getTime() - last.getTime() < 80 * 864e5) continue;
    return t;
  }
  return new Date(after.getTime() + 30 * 864e5);
}
function nextRuns(c: Cadence, tz: string, k: number, last?: string | null): string[] {
  const out: string[] = []; let from = new Date(), prev: Date | null = last ? new Date(last) : null;
  for (let i = 0; i < k; i++) { const t = nextAt(c, tz, from, prev); out.push(t.toISOString()); from = t; prev = t; }
  return out;
}
/** The next real time for a card: the server's, unless it's already passed (then worked out from the cadence). */
function upcoming(c: Card, tz: string): string | null {
  const now = Date.now(); const list = [c.nextAt, ...c.next3].filter((x): x is string => !!x && Date.parse(x) > now);
  const first = list[0] ?? (c.kind === "timed" ? nextRuns(c.cadence, tz, 1, c.last.at)[0]! : null);
  if (!first || !c.skipNext) return first;
  return list[1] ?? nextAt(c.cadence, tz, new Date(first), new Date(first)).toISOString();
}
const normCad = (c: Cadence): Cadence => ({ every: c.every, time: c.time, ...(c.every === "night" ? {} : { weekday: c.weekday ?? 1 }), ...(c.every === "month" || c.every === "3months" ? { nth: c.nth ?? 1 } : {}) });
const sameCad = (a: Cadence, b: Cadence) => JSON.stringify(normCad(a)) === JSON.stringify(normCad(b));

/** What a schedule needs before it can run, or where its settings live: a real link to that page. */
function linkFor(key: string): { need: [string, string]; change?: [string, string] } | null {
  const k = key.split("#")[0]!;
  if (k === "search.ai_check" || k === "search.ai_questions") return { need: ["Add questions", "/ai/prompts#manage"], change: ["Change questions", "/ai/prompts#manage"] };
  if (k === "search.rank_check" || k === "search.rank_market") return { need: ["Open your plan", "/search"], change: ["Change keywords in your plan", "/search"] };
  if (k === "search.competitor_refresh" || k === "search.new_fill" || k === "search.watch_competitor" || k === "social.linkedin_read" || k === "search.triggered")
    return { need: ["Add your website", "/company/brain"], change: ["Change competitors and markets", "/search/settings?tab=competitors"] };
  if (k === "workspace.site_reread") return { need: ["Add your website", "/company/brain"] };
  if (k === "competitors.watch_daily") return { need: ["Add a competitor", "/competitors"], change: ["Choose competitors", "/competitors"] };
  return null;
}
/** The cost in dollars, once per card: a month for regular schedules, a run for the nightly read and the 3-monthly refresh. */
/** "every Monday at 9:00 AM" / "on the first Monday of every month at 10:30 AM", to sit inside a sentence. */
export function runsWhen(c: Cadence) { const d = describeCadence(c); return /^(First|Second|Third|Fourth)\b/.test(d) ? `on the ${d[0]!.toLowerCase()}${d.slice(1)}` : d.replace(/^Every/, "every"); }
function creditLine(c: Card) {
  const per = c.cadence.every === "night" ? 30 : c.cadence.every === "2xweek" ? 9 : c.cadence.every === "week" ? 4 : c.cadence.every === "2weeks" ? 2 : c.cadence.every === "month" ? 1 : 0;
  if (c.kind === "rule") return cents(c.credits, "run");
  if (per) return cents(c.credits * per, "mo");
  return cents(c.credits, "run");
}
/** Each schedule's own icon and color, so they're told apart at a glance. */
const ICONS: Record<string, { icon: string; tint: string }> = {
  "search.competitor_refresh": { icon: "radar", tint: "var(--ag-search)" },
  "search.new_fill": { icon: "plus", tint: "var(--ag-creatives)" },
  "search.rank_check": { icon: "target", tint: "var(--ok)" },
  "search.ai_check": { icon: "sparkles", tint: "var(--ag-app)" },
  "search.triggered": { icon: "zap", tint: "var(--amber)" },
  "workspace.site_reread": { icon: "globe", tint: "var(--n600)" },
  "search.watch_competitor": { icon: "eye", tint: "var(--ag-search)" },
  "search.rank_market": { icon: "target", tint: "var(--ok)" },
  "search.ai_questions": { icon: "sparkles", tint: "var(--ag-app)" },
  "social.linkedin_read": { icon: "users", tint: "var(--ag-social)" },
  "workspace.cmo_email": { icon: "mail", tint: "var(--ag-newsletter)" },
  "competitors.watch_daily": { icon: "eye", tint: "var(--amber)" },
};
const iconOf = (key: string) => ICONS[key] ?? ICONS[key.split("#")[0]!] ?? { icon: "clock", tint: "var(--acc)" };
const FOLD = 8;   // a group folds only when it's genuinely long
const Tick = () => <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5" /></svg>;

export function Schedules({ onChange }: { onChange?: () => void }) {
  const [d, setD] = useState<Data | null>(null);
  const [err, setErr] = useState("");
  const [edit, setEdit] = useState<Card | null>(null);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [menu, setMenu] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);   // "Turn on an automatic schedule?" open for this one
  const [adding, setAdding] = useState(false);
  const tzSet = useRef(false);
  // Demo keeps the site in this browser only, so the server says "Starts once your website is read" after it was read.
  const st = useStore(); const siteKnown = !isLive() && !!st.context?.site;   // has the company got a zone yet (read fresh, not from a stale render)
  const load = () => fetch("/api/schedules", { cache: "no-store" }).then((r) => (r.ok ? r.json() : Promise.reject(r.status))).then((x: Data) => { tzSet.current = !!x.tz; setD(siteKnown ? { ...x, cards: x.cards.map((c) => (c.why === "Starts once your website is read" ? { ...c, applies: true, why: undefined } : c)) } : x); setErr(""); }).catch(() => setErr("Couldn't load schedules."));
  useEffect(() => { void load(); }, []);
  // "Change when" elsewhere (e.g. Competitors) links here as /activity#<key>: open that schedule's editor.
  const [hashDone, setHashDone] = useState(false);
  useEffect(() => { if (!d || hashDone) return; setHashDone(true); const k = decodeURIComponent(location.hash.slice(1)); const c = d.cards.find((x) => x.key === k); if (c) setEdit(c); }, [d, hashDone]);
  useEffect(() => { if (!menu) return; const close = () => setMenu(null); addEventListener("click", close); return () => removeEventListener("click", close); }, [menu]);
  // One time zone for the company. The browser's zone is only sent the first time (before one is set), so a zone picked in
  // the editor isn't overwritten by the next switch flipped on another computer.
  // A workspace without a zone runs on New York time, not the browser's.
  const zone = canonTz(d?.tz) || US_TZ;
  const send = async (body: Record<string, unknown>): Promise<string | null> => {
    const r = await fetch("/api/schedules", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ ...(tzSet.current ? {} : { tz: US_TZ }), ...body }) }).catch(() => null);
    if (r?.ok && body.tz) tzSet.current = true;
    if (!r) return "Couldn't reach the server. Try again.";
    return r.ok ? null : (await r.json().catch(() => ({}))).error ?? "That didn't work. Try again.";
  };
  const post = async (body: Record<string, unknown>) => {
    setBusy(String(body.key)); setErr(""); setMenu(null);
    const e = await send(body); if (e) setErr(e);
    await load(); setBusy(null); onChange?.(); return !e;
  };
  /** Save from the editor: the card shows the new timing at once, then the server's next times replace it in place. */
  const saveEdit = async (c: Card, patch: { cadence?: Cadence; maxPerMonth?: number; tz?: string }): Promise<string | null> => {
    const e = await send({ key: c.key, ...patch });
    if (e) return e;
    setD((x) => x && { ...x, tz: patch.tz ?? x.tz, cards: x.cards.map((k) => k.key !== c.key ? k : { ...k, cadence: patch.cadence ? { ...k.cadence, ...patch.cadence } : k.cadence, maxPerMonth: patch.maxPerMonth ?? k.maxPerMonth, nextAt: patch.cadence || patch.tz ? null : k.nextAt, next3: patch.cadence || patch.tz ? [] : k.next3 }) });
    // A new zone moves every schedule's next time: have the server work each one out again in the new zone.
    if (patch.tz) for (const k of d?.cards ?? []) if (k.key !== c.key && k.kind === "timed" && !(k.locked && !d?.staff)) await send({ key: k.key, tz: patch.tz });
    await load(); onChange?.(); return null;
  };
  const groups = useMemo(() => {
    const g = new Map<string, Card[]>();
    for (const c of d?.cards ?? []) g.set(c.agent, [...(g.get(c.agent) ?? []), c]);
    return [...g.entries()];
  }, [d]);
  if (!d) return err ? <div className="small dim">{err}</div> : <div className="small dim">Loading schedules…</div>;
  const elseFold = !open.__else && d.elsewhere.length > FOLD;
  return (
    <div className="schedwrap">
      <div className="sechead"><h2>Schedules</h2><span className="row" style={{ gap: 12 }}><span className="tiny dim" title="Costs are estimates from what each has cost before">Times in {tzLabel(zone)}</span><button className="btn primary small" onClick={() => setAdding(true)}><Icon name="plus" size={13} />New schedule</button></span></div>
      {err && <div className="small" style={{ color: "var(--er)" }}>{err}</div>}
      {groups.map(([agent, list]) => {
        const folded = !open[agent] && list.length > FOLD;
        const on = list.filter((c) => c.enabled && c.applies).length;
        return (
          <div key={agent} className="schedgroup">
            <div className="schedgroup-h">
              <span className="row" style={{ gap: 10 }}>{agent === "workspace" ? <Glyph icon="home" tint="var(--n500)" size={24} /> : <AgentMark agent={agent} size={24} />}<b>{AGENT[agent]?.[0] ?? agent}</b></span>
              <span className="tiny dim">{on} of {list.length} running</span>
            </div>
            <div className="schedgrid">
              {(folded ? list.slice(0, FOLD) : list).map((c) => {
                const waiting = !c.applies;
                const canEdit = !(c.locked && !d.staff);
                const state = waiting ? "waiting" : !c.enabled ? "off" : c.last.status === "failed" ? "failed" : c.last.status === "out_of_credits" ? "credits" : "on";
                const meta = iconOf(c.key);
                const next = c.kind === "timed" ? upcoming(c, zone) : null;
                const fix = linkFor(c.key);
                return (
                  <div key={c.key} id={c.key} className={`schedcard is-${state}`}>
                    <div className="schedcard-top">
                      <Glyph icon={meta.icon} tint={state === "on" || state === "failed" || state === "credits" ? meta.tint : "var(--n400)"} size={34} />
                      <div className="schedcard-name">
                        <b>{c.title}</b>
                        <span className="schedcard-kind">{c.kind === "rule" ? <><Icon name="zap" size={11} />Automatic</> : <><Icon name="clock" size={11} />Recurring</>}{c.added && <> · Added by you</>}{c.locked && <> · <Icon name="lock" size={11} />Locked</>}</span>
                      </div>
                      {canEdit && <button className="btn small schededit" onClick={() => setEdit(c)}><Icon name="pen" size={12} />Edit</button>}
                      {waiting ? <span className="tag mute" title={c.why}>Waiting</span> : (
                        <label className="sched-sw" title={c.enabled ? "Turn off" : "Turn on"}>
                          <input type="checkbox" role="switch" aria-label={`${c.title}: ${c.enabled ? "on" : "off"}`} checked={c.enabled || asking === c.key} disabled={busy === c.key || !canEdit} onChange={(e) => { if (e.target.checked) setAsking(c.key); else if (asking === c.key) setAsking(null); else void post({ key: c.key, enabled: false }); }} />
                        </label>
                      )}
                    </div>
                    <button className="sched-chip" disabled={!canEdit} onClick={() => setEdit(c)} title={c.kind === "rule" ? "Change the monthly limit" : `Change when · ${tzLabel(zone)}`}><Icon name={c.kind === "rule" ? "zap" : "calendar"} size={12} />{c.kind === "rule" ? `Once a week per competitor · up to ${c.maxPerMonth ?? 5} a month` : describeCadence(c.cadence)}</button>
                    {asking === c.key && <div className="schedask-confirm" style={{ margin: "0 0 4px" }} role="alertdialog" aria-label={`Turn on ${c.title}?`}>
                      <b className="small">Turn on an automatic schedule?</b>
                      <span className="small">“{c.title}” runs on its own {c.kind === "rule" ? "when its rule is met" : runsWhen(c.cadence)} and costs <b>{c.credits > 0 ? `about ${creditLine(c).replace("/mo", " a month").replace("/run", " a run")}` : "nothing"}</b>, paid from your wallet.</span>
                      <span className="tiny dim">{c.covers}. Switch it off here any time.</span>
                      <div className="row" style={{ gap: 8 }}><button className="btn primary small" disabled={busy === c.key} onClick={() => { setAsking(null); void post({ key: c.key, enabled: true }); }}>Turn on</button><button className="btn small" onClick={() => { setAsking(null); setEdit(c); }}>Change when</button><button className="btn ghost small" onClick={() => setAsking(null)}>Cancel</button></div>
                    </div>}
                    <div className="schedcard-foot">
                      {state === "waiting" ? <span className="dim schedwait">{c.why}{fix && <> · <Link className="linkbtn" href={fix.need[1]}>{fix.need[0]}</Link></>}</span>
                        : state === "off" ? <span className="dim">Off · nothing will run</span>
                        : state === "failed" ? <span className="schedbad"><Icon name="info" size={12} />Last run didn&apos;t work · trying again</span>
                        : state === "credits" ? <span className="schedwarn"><Icon name="info" size={12} />Not enough in your wallet · paused until next time</span>
                        : c.kind === "rule" ? <span><b>{c.usedThisMonth ?? 0} of {c.maxPerMonth ?? "–"}</b> this month</span>
                        : next ? <span>Next <b>{when(next, zone)}</b>{c.skipNext ? <span className="dim"> · skipping one</span> : null}</span> : null}
                      <span className="grow" />
                      {state !== "waiting" && state !== "off" && c.credits > 0 && <span className="schedcredits" title="Estimated from what this has cost before">{creditLine(c)}</span>}
                      <span className="schedmenu">
                        <button className="btn ghost small schedmenu-btn" aria-label={`More for ${c.title}`} aria-expanded={menu === c.key} onClick={(e) => { e.stopPropagation(); setMenu(menu === c.key ? null : c.key); }}><Icon name="dots" size={14} /></button>
                        {menu === c.key && (
                          <span className="schedmenu-pop" role="menu" onClick={(e) => e.stopPropagation()}>
                            {c.kind === "timed" && !waiting && c.enabled && <button role="menuitem" disabled={busy === c.key} onClick={() => post({ key: c.key, run: true })}><span><Icon name="play" size={12} /> Run now</span>{c.credits > 0 && <span className="dim">{cents(c.credits)}</span>}</button>}
                            {c.kind === "timed" && !waiting && c.enabled && canEdit && <button role="menuitem" onClick={() => post({ key: c.key, skipNext: !c.skipNext })}><span><Icon name="pause" size={12} /> {c.skipNext ? "Don't skip the next run" : "Skip the next run"}</span></button>}
                            {c.more && canEdit && <button role="menuitem" disabled={busy === c.key} onClick={() => post({ key: c.key, checkAll: c.more!.upTo, ...(c.more!.capUsd ? { capUsd: c.more!.capUsd } : {}) })}><span>Check all {c.more.all}, not {c.more.now}{c.more.capUsd ? ` (up to $${c.more.capUsd} a month)` : ""}</span><span className="dim">{cents(c.more.credits)}</span></button>}
                            {c.added && canEdit && <button role="menuitem" className="danger" onClick={() => { if (confirm(`Delete “${c.title}”?`)) void post({ key: c.key, remove: true }); }}><span><Icon name="x" size={12} /> Delete schedule</span></button>}
                            <span className="schedmenu-note">{waiting ? c.why : c.covers}{c.last.at ? ` · Last: ${when(c.last.at, zone)}${c.last.note ? ` · ${c.last.note}` : ""}` : ""}</span>
                          </span>
                        )}
                      </span>
                    </div>
                  </div>
                );
              })}
            </div>
            {list.length > FOLD && <button className="linkbtn small" onClick={() => setOpen((o) => ({ ...o, [agent]: !o[agent] }))}>{folded ? `Show all ${list.length}` : "Show fewer"}</button>}
          </div>
        );
      })}
      {d.elsewhere.length > 0 && (
        <div className="schedgroup">
          <div className="schedgroup-h"><span className="small"><b>Also scheduled</b></span><span className="tiny dim">Managed on their own pages</span></div>
          <div className="schedlist">{(elseFold ? d.elsewhere.slice(0, FOLD) : d.elsewhere).map((x, i) => (
            <Link key={i} href={x.href} className="schedelse-r"><span className="actagent"><i style={{ background: AGENT[x.agent]?.[1] }} />{AGENT[x.agent]?.[0] ?? x.agent}</span><span className="grow clamp1"><b>{x.title}</b> <span className="dim">· {x.detail.replace(/every (daily|weekly|monthly)/i, "$1")}</span></span><span className="small">{when(x.when, zone)}</span><Icon name="chevron" size={12} /></Link>
          ))}</div>
          {d.elsewhere.length > FOLD && <button className="linkbtn small" onClick={() => setOpen((o) => ({ ...o, __else: !o.__else }))}>{elseFold ? `Show all ${d.elsewhere.length}` : "Show fewer"}</button>}
        </div>
      )}
      {edit && <EditSchedule c={d.cards.find((x) => x.key === edit.key) ?? edit} zone={zone} onClose={() => setEdit(null)} save={async (patch) => { const e = await saveEdit(edit, patch); if (!e) setEdit(null); return e; }} />}
      {adding && <AddSchedule types={d.addable} choices={d.choices} zone={zone} onClose={() => setAdding(false)} save={async (add, tz) => { const e = await send({ key: "", add, ...(tz && tz !== zone ? { tz } : {}) }); if (e) return e; await load(); onChange?.(); setAdding(false); return null; }} />}
    </div>
  );
}

// ---- Fields shared by Edit and New ------------------------------------------------------------------------------------

/** A time, picked from a list in half hours, shown in US style (9:30 AM). No typing. */
function TimeSelect({ value, onChange }: { value: string; onChange: (t: string) => void }) {
  const list = TIMES.includes(value) || !TIME_RE.test(value) ? TIMES : [...TIMES, value].sort();
  return <select className="input schedtime" aria-label="Time" value={value} onChange={(e) => onChange(e.target.value)}>{list.map((t) => <option key={t} value={t}>{clock(t)}</option>)}</select>;
}

/** The time zone as a name people know, with Change: a searchable list (common zones first, any zone by search). */
function ZoneField({ tz, onChange }: { tz: string; onChange: (tz: string) => void }) {
  const [picking, setPicking] = useState(false);
  const [qy, setQy] = useState("");
  const mine = localTz();
  const now = new Date();
  const list = useMemo(() => {
    if (!picking) return [];
    const all: string[] = qy.trim() ? (() => { try { return [...ZONES.map((z) => z[0]), ...Intl.supportedValuesOf("timeZone").map(canonTz)]; } catch { return ZONES.map((z) => z[0]); } })() : [...(mine ? [mine] : []), ...ZONES.map((z) => z[0])];
    const seen = new Set<string>(); const words = qy.trim().toLowerCase().split(/\s+/).filter(Boolean);
    return all.filter((z) => { if (seen.has(z) || !validTz(z)) return false; seen.add(z); const hay = `${tzLabel(z)} ${z.replace(/_/g, " ")} ${zoneName(z, "longGeneric")} ${zoneName(z, "shortOffset")}`.toLowerCase(); return words.every((w) => hay.includes(w)); })
      .sort((a, b) => (a === mine ? -1 : b === mine ? 1 : 0) || (qy ? 0 : offsetMin(a, now) - offsetMin(b, now)))
      .slice(0, 60);
  }, [picking, qy, mine]);   // eslint-disable-line react-hooks/exhaustive-deps
  const nowIn = (z: string) => { try { return new Intl.DateTimeFormat(undefined, { ...HM, timeZone: z }).format(now); } catch { return ""; } };
  return (
    <div className="schedzone">
      <div className="row" style={{ gap: 8 }}>
        <Icon name="globe" size={13} />
        <span className="small" title={tz}>{tzLabel(tz)}</span>
        {!picking && <button type="button" className="linkbtn small" onClick={() => { setQy(""); setPicking(true); }}>Change</button>}
      </div>
      {picking && (
        <div className="schedzone-pick" onKeyDown={(e) => { if (e.key === "Escape") { e.stopPropagation(); e.nativeEvent.stopImmediatePropagation(); setPicking(false); } }}>
          <div className="schedzone-q"><Icon name="search" size={13} /><input autoFocus aria-label="Search time zones" placeholder="Search a city or country" value={qy} onChange={(e) => setQy(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter" && list[0]) { e.preventDefault(); onChange(list[0]); setPicking(false); } }} /><button type="button" className="linkbtn small" onClick={() => setPicking(false)}>Done</button></div>
          <div className="schedzone-list" role="listbox" aria-label="Time zones">
            {list.length ? list.map((z) => (
              <button type="button" role="option" aria-selected={z === tz} key={z} className={z === tz ? "on" : ""} onClick={() => { onChange(z); setPicking(false); }}>
                <span className="schedzone-tick">{z === tz ? <Tick /> : null}</span>
                <span className="grow clamp1">{tzLabel(z)}{z === mine && <span className="dim"> · this computer</span>}</span>
                <span className="dim tnum">{nowIn(z)}</span>
              </button>
            )) : <div className="small dim" style={{ padding: "10px 12px" }}>No time zone matches “{qy}”</div>}
          </div>
        </div>
      )}
    </div>
  );
}

/** How often, which day, what time, which zone. */
export function WhenFields({ cad, setCad, every, tz, setTz }: { cad: Cadence; setCad: (c: Cadence) => void; every: Every[]; tz: string; setTz: (tz: string) => void }) {
  const monthly = cad.every === "month" || cad.every === "3months";
  const pickEvery = (e: Every) => setCad({ ...cad, every: e, weekday: e === "night" ? cad.weekday : cad.weekday ?? 1, nth: e === "month" || e === "3months" ? cad.nth ?? 1 : cad.nth });
  const daySelect = <select className="input" aria-label="Day" value={cad.weekday ?? 1} onChange={(e) => setCad({ ...cad, weekday: Number(e.target.value) })}>{DAY_ORDER.map((i) => <option key={i} value={i}>{DAYS[i]}</option>)}</select>;
  return <>
    {every.length > 1 && <div className="schedfield"><label className="schedlab">How often</label>
      <div className="seg schedseg" role="radiogroup" aria-label="How often">{every.map((e) => <button type="button" role="radio" aria-checked={cad.every === e} key={e} className={cad.every === e ? "on" : ""} onClick={() => pickEvery(e)}>{EVERY[e]}</button>)}</div>
    </div>}
    {cad.every !== "night" && <div className="schedfield"><label className="schedlab">{monthly ? "Day of the month" : "Day"}</label>
      {monthly ? (
        <div className="schedsentence">
          <select className="input" aria-label="Which week" value={cad.nth ?? 1} onChange={(e) => setCad({ ...cad, nth: Number(e.target.value) })}>{[1, 2, 3, 4].map((k) => <option key={k} value={k}>{NTH[k]}</option>)}</select>
          {daySelect}
          <span className="small dim">{cad.every === "3months" ? "of every 3rd month" : "of every month"}</span>
        </div>
      ) : <div className="schedsentence">{daySelect}{cad.every === "2weeks" && <span className="small dim">every other week</span>}{cad.every === "2xweek" && <span className="small dim">and {DAYS[((cad.weekday ?? 1) + 3) % 7]}</span>}</div>}
    </div>}
    <div className="schedfield"><label className="schedlab">Time</label>
      <div className="schedsentence"><TimeSelect value={cad.time} onChange={(t) => setCad({ ...cad, time: t })} /></div>
      <ZoneField tz={tz} onChange={setTz} />
    </div>
  </>;
}
export const validCad = (c: Cadence, every: Every[]) => (!every.length || every.includes(c.every)) && TIME_RE.test(c.time)
  && (c.every === "night" || (Number.isInteger(c.weekday ?? 1) && (c.weekday ?? 1) >= 0 && (c.weekday ?? 1) <= 6))
  && (!(c.every === "month" || c.every === "3months") || [1, 2, 3, 4].includes(c.nth ?? 1));

function NextRuns({ runs, tz, credits, skipFirst }: { runs: string[]; tz: string; credits: number; skipFirst?: boolean }) {
  if (!runs.length) return null;
  return <div className="schedfield"><label className="schedlab">Next runs</label>
    <div className="schedprev">{runs.map((t, i) => <div key={t} className={`schedprev-r${skipFirst && i === 0 ? " skip" : ""}`}><span>{when(t, tz)}</span>{skipFirst && i === 0 ? <span className="dim">Skipped</span> : credits > 0 ? <span className="dim tnum">{cents(credits)}</span> : null}</div>)}</div>
  </div>;
}

function EditSchedule({ c, zone, onClose, save }: { c: Card; zone: string; onClose: () => void; save: (patch: { cadence?: Cadence; maxPerMonth?: number; tz?: string }) => Promise<string | null> }) {
  const start = useMemo(() => normCad(c.cadence), [c.key]);   // eslint-disable-line react-hooks/exhaustive-deps
  const [cad, setCad] = useState<Cadence>(start);
  const [tz, setTz] = useState(zone);
  const startMax = c.maxPerMonth ?? 5;
  const [max, setMax] = useState<number>(startMax);
  const [saving, setSaving] = useState(false);
  const [err, setErr] = useState("");
  const timed = c.kind === "timed";
  const ok = timed ? validCad(cad, c.every) && validTz(tz) : max >= 1 && max <= 50;
  const cadChanged = timed && !sameCad(cad, start), tzChanged = canonTz(tz) !== canonTz(zone);
  const dirty = timed ? cadChanged || tzChanged : max !== startMax;
  const preview = useMemo(() => (timed && ok ? nextRuns(cad, tz, 3, c.last.at) : []), [cad, tz, ok, timed, c.last.at]);
  const fix = linkFor(c.key);
  const meta = iconOf(c.key);
  const willRun = c.applies && c.enabled;
  const MAXES = [...new Set([1, 2, 3, 5, 10, 15, 20, 30, 50, startMax])].sort((a, b) => a - b);
  const submit = async () => {
    if (!ok || !dirty || saving) return;
    setSaving(true); setErr("");
    const e = await save(timed ? { ...(cadChanged ? { cadence: normCad(cad) } : {}), ...(tzChanged ? { tz } : {}) } : { maxPerMonth: max });
    setSaving(false); if (e) setErr(e);
  };
  return (
    <Drawer onClose={onClose}>
      <form className="schededitor" onSubmit={(e) => { e.preventDefault(); void submit(); }}>
        <div className="schededitor-h">
          <Glyph icon={meta.icon} tint={meta.tint} size={36} />
          <div className="grow" style={{ minWidth: 0 }}><h2>{c.title}</h2><div className="tiny dim">{AGENT[c.agent]?.[0]} · {timed ? "Recurring" : "Automatic"}{!c.enabled && c.applies ? " · Off" : ""}</div></div>
          <button type="button" className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button>
        </div>
        {!c.applies && <div className="schedneed"><Icon name="info" size={14} /><span className="grow">{c.why ?? "Waiting"}</span>{fix && <Link className="btn small" href={fix.need[1]}>{fix.need[0]}</Link>}</div>}
        {timed ? <>
          <WhenFields cad={cad} setCad={setCad} every={c.every} tz={tz} setTz={setTz} />
          {tzChanged && <span className="tiny dim" style={{ marginTop: -10 }}>One time zone for all your schedules; the others move with it</span>}
        </> : (
          <div className="schedfield"><label className="schedlab" htmlFor="schedmax">At most a month</label>
            <div className="schedsentence"><select id="schedmax" className="input" value={max} onChange={(e) => setMax(Number(e.target.value))}>{MAXES.map((k) => <option key={k} value={k}>{k} re-read{k === 1 ? "" : "s"}</option>)}</select></div>
            {c.applies && c.credits > 0 && <span className="tiny dim">{cents(c.credits)} each · at most {cents(c.credits * max)} a month</span>}
          </div>
        )}
        {c.applies && <div className="schedfield"><label className="schedlab">What it covers</label><div className="small">{c.covers}</div>
          {fix?.change && <Link className="linkbtn small" href={fix.change[1]}>{fix.change[0]} →</Link>}</div>}
        {timed && <NextRuns runs={preview} tz={tz} credits={willRun ? c.credits : 0} skipFirst={c.skipNext && !cadChanged && !tzChanged} />}
        {timed && !willRun && preview.length > 0 && <span className="tiny dim" style={{ marginTop: -10 }}>{!c.applies ? "Runs at these times once it's ready" : "Off · turn it on to run at these times"}</span>}
        <div className="schededitor-f">
          <span className={`tiny ${err ? "" : "dim"}`} style={err ? { color: "var(--er)" } : undefined} role={err ? "alert" : undefined}>{err || (dirty ? "Applies from the next run" : "No changes yet")}</span>
          <div className="row" style={{ gap: 8 }}><button type="button" className="btn" onClick={onClose}>Cancel</button>
            <button type="submit" className="btn primary" disabled={!ok || !dirty || saving}>{saving ? "Saving…" : "Save schedule"}</button></div>
        </div>
      </form>
    </Drawer>
  );
}

/** New schedule: pick what to add, say what it covers and when, see the next runs and their cost, save.
 *  Plays and LinkedIn posts are scheduled on their own pages, so they're links here. */
function AddSchedule({ types, choices, zone, onClose, save }: { types: Addable[]; choices: Choices; zone: string; onClose: () => void; save: (add: { type: string; params: Record<string, unknown>; cadence: Cadence }, tz?: string) => Promise<string | null> }) {
  const [t, setT] = useState<Addable | null>(null);
  const [cad, setCad] = useState<Cadence | null>(null);
  const [tz, setTz] = useState(zone);
  const [domain, setDomain] = useState(choices.competitors[0] ?? "");
  const [market, setMarket] = useState(choices.mainMarket);
  const [keywords, setKeywords] = useState("");
  const [questions, setQuestions] = useState("");
  const [to, setTo] = useState<string[]>(choices.members.slice(0, 1));
  const [extra, setExtra] = useState("");
  const [credits, setCredits] = useState<number | null>(null);
  const [saving, setSaving] = useState(false);
  const [err, setErr] = useState("");
  const pick = (x: Addable) => { setT(x); setCad(normCad(x.dflt)); };
  const recipients = [...to, ...extra.split(/[\s,]+/).filter((x) => /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(x))];
  const params: Record<string, unknown> = { domain, market, keywords, questions, recipients };
  const ok = !!t && !!cad && validCad(cad, t.every) && validTz(tz)
    && (!t.fields.includes("domain") || !!domain) && (!t.fields.includes("questions") || !!questions.trim()) && (!t.fields.includes("recipients") || recipients.length > 0);
  const preview = useMemo(() => (cad && t && validCad(cad, t.every) && validTz(tz) ? nextRuns(cad, tz, 3) : []), [cad, t, tz]);
  useEffect(() => {
    if (!t) return;
    const h = setTimeout(() => { void fetch("/api/schedules", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ estimate: { type: t.type, params } }) })
      .then((r) => r.json()).then((x) => setCredits(Number(x.credits ?? 0))).catch(() => setCredits(null)); }, 300);
    return () => clearTimeout(h);
  }, [t, domain, market, keywords, questions]);   // eslint-disable-line react-hooks/exhaustive-deps
  const perMonth = cad ? (cad.every === "2xweek" ? 9 : cad.every === "week" ? 4 : cad.every === "2weeks" ? 2 : cad.every === "month" ? 1 : 0) : 0;
  const submit = async () => { if (!ok || saving || !t || !cad) return; setSaving(true); setErr(""); const e = await save({ type: t.type, params, cadence: normCad(cad) }, canonTz(tz) !== canonTz(zone) ? tz : undefined); setSaving(false); if (e) setErr(e); };
  return (
    <Drawer onClose={onClose}>
      <div className="schededitor">
        <div className="schededitor-h"><h2 className="grow">{t ? t.title : "New schedule"}</h2><button className="btn ghost small" aria-label="Close" onClick={onClose}><Icon name="x" size={14} /></button></div>
        {!t ? (
          <div className="col" style={{ gap: 8 }}>
            {types.map((x) => (
              <button key={x.type} className="schedpick" onClick={() => pick(x)}>
                <Glyph icon={iconOf(x.type).icon} tint={iconOf(x.type).tint} size={32} />
                <span className="col" style={{ gap: 2, minWidth: 0 }}><b>{x.title}</b><span className="small dim">{x.desc}</span></span>
              </button>
            ))}
            <div className="tiny dim" style={{ marginTop: 6 }}>Scheduled on their own pages</div>
            <Link className="schedpick" href="/outbound/plays?new=1"><Glyph icon="send" tint="var(--ag-outbound)" size={32} /><span className="col" style={{ gap: 2 }}><b>An Outbound play</b><span className="small dim">Find and reach accounts on a schedule</span></span></Link>
            <Link className="schedpick" href="/social/write"><Glyph icon="calendar" tint="var(--ag-social)" size={32} /><span className="col" style={{ gap: 2 }}><b>A LinkedIn post</b><span className="small dim">Write it, then pick its slot</span></span></Link>
          </div>
        ) : <>
          <button className="linkbtn small" style={{ alignSelf: "flex-start", marginTop: -10 }} onClick={() => setT(null)}>← Pick something else</button>
          {t.fields.includes("domain") && <div className="schedfield"><label className="schedlab">Competitor</label>
            {choices.competitors.length ? <select className="input" value={domain} onChange={(e) => setDomain(e.target.value)}>{choices.competitors.map((c) => <option key={c}>{c}</option>)}</select>
              : <><input className="input" placeholder="competitor.com" value={domain} onChange={(e) => setDomain(e.target.value)} /><Link className="linkbtn small" href="/search/settings?tab=competitors">Add competitors in Search settings →</Link></>}</div>}
          {t.fields.includes("market") && <div className="schedfield"><label className="schedlab">Market</label>
            <select className="input" value={market} onChange={(e) => setMarket(e.target.value)}>{choices.markets.map((c) => <option key={c}>{c}</option>)}</select></div>}
          {t.fields.includes("keywords") && <div className="schedfield"><label className="schedlab">Keywords</label>
            <textarea className="input" rows={3} placeholder="Leave empty to use your plan's keywords, or one per line" value={keywords} onChange={(e) => setKeywords(e.target.value)} /></div>}
          {t.fields.includes("questions") && <div className="schedfield"><label className="schedlab">Questions</label>
            <textarea className="input" rows={4} placeholder={"One per line, as a buyer would ask\nWho are the best VAPT companies in India?"} value={questions} onChange={(e) => setQuestions(e.target.value)} /></div>}
          {t.fields.includes("recipients") && <div className="schedfield"><label className="schedlab">Send to</label>
            {choices.members.map((m) => <label key={m} className="row small" style={{ gap: 8 }}><input type="checkbox" checked={to.includes(m)} onChange={(e) => setTo(e.target.checked ? [...to, m] : to.filter((x) => x !== m))} />{m}</label>)}
            <input className="input" placeholder="Anyone else: founder@company.com" value={extra} onChange={(e) => setExtra(e.target.value)} /></div>}
          {cad && <WhenFields cad={cad} setCad={setCad} every={t.every} tz={tz} setTz={setTz} />}
          <NextRuns runs={preview} tz={tz} credits={ok ? credits ?? 0 : 0} />
          {ok && credits !== null && credits > 0 && <span className="tiny dim" style={{ marginTop: -10 }}>{perMonth ? cents(credits * perMonth, "mo") : cents(credits, "run")}</span>}
          <div className="schededitor-f">
            <span className="tiny dim" style={err ? { color: "var(--er)" } : undefined} role={err ? "alert" : undefined}>{err || "Change or delete it any time"}</span>
            <div className="row" style={{ gap: 8 }}><button className="btn" onClick={onClose}>Cancel</button>
              <button className="btn primary" disabled={!ok || saving} onClick={() => void submit()}>{saving ? "Adding…" : "Add schedule"}</button></div>
          </div>
        </>}
      </div>
    </Drawer>
  );
}
