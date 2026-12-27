"use client";
import { t, msg, tx } from "@/lib/i18n";

// Pattern 5 · Schedule editor: every scheduled job changed the same way, from Work, the agent profile or the thing
// itself. Frequency (daily · weekly · monthly), the day (BoardUI's Date picker for monthly/one-off) and time, Run now,
// Skip next (with Undo), the next run date, the price, on/off.
import { fmtClock } from "@/lib/dates";
import { getLocalTimeZone, today, type CalendarDate } from "@internationalized/date";
import { useEffect, useMemo, useState } from "react";
import { useFrame } from "../frame";
import { addSchedules, type PayFrom } from "./registry";
import { DatePicker } from "@/components/agent-ui/base/date-picker/date-picker";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { cx } from "@/components/agent-ui/utils/cx";
import { priceLine } from "../hint";

export type Frequency = "every15" | "hourly" | "every4h" | "every6h" | "daily" | "weekdays" | "weekly" | "biweekly" | "monthly" | "custom";
/** `custom`: several days, several times a day, every few days, weeks or months, the last day (monthDays -1) or the nth
 *  weekday of a month, as the server keeps it (crates/areas/src/b/repeat.rs). */
export type ScheduleValue = { frequency: Frequency; weekday?: number; monthDay?: number; time: string; on: boolean;
  unit?: "day" | "week" | "month"; every?: number; weekdays?: number[]; monthDays?: number[]; nth?: { n: number; weekday: number }; times?: string[] };
export type ScheduleProps = {
  name: string;
  /** "$0.08 a run", said inside Run now. */
  price?: string;
  value: ScheduleValue;
  /** Saves on the server; a rejection puts the control back (nothing shows as done until the server took it). Without
   *  it the editor is read-only: a control that changes nothing is never shown. */
  onChange?: (v: ScheduleValue) => void | Promise<unknown>;
  /** Starts a run on the server ("Started" only once it did). Without it there's no Run now. */
  onRunNow?: () => void | Promise<unknown>;
  /** Skips (or with undo, puts back) the next run on the server. Without it there's no Skip next. */
  onSkip?: (undo: boolean) => Promise<unknown>;
  /** Read-only (a teammate who can't change it): shows the line, no controls. */
  readOnly?: boolean;
  /** Start open (the thing's own page, the right panel) or as one line. */
  open?: boolean;
  /** Its id in the schedules registry (default: from the name). A listed schedule's row opens it in the right panel. */
  id?: string;
  /** Rendered inside the schedule's own panel: the row toggles the controls instead of opening a panel. */
  inPanel?: boolean;
  /** Who it belongs to, for the Library's Scheduled tab. */
  agent?: string;
  /** Which budget its runs pay from (named budgets only), and saving a new pick. */
  payFrom?: PayFrom;
  onPayFrom?: (budgetId: string | null) => void;
  /** The next run as the server keeps it (ISO). */
  nextAt?: string;
  /** The time zone its times are in (default New York). */
  tz?: string;
};

const DAYS = [msg("Sun"), msg("Mon"), msg("Tue"), msg("Wed"), msg("Thu"), msg("Fri"), msg("Sat")];
const FULL = [msg("Sundays"), msg("Mondays"), msg("Tuesdays"), msg("Wednesdays"), msg("Thursdays"), msg("Fridays"), msg("Saturdays")];
const ONE = [msg("Sunday"), msg("Monday"), msg("Tuesday"), msg("Wednesday"), msg("Thursday"), msg("Friday"), msg("Saturday")];
// Two-digit hours, as the server keeps and accepts them ("09:00"; "7:00" was refused as "That timing isn't
// valid", so no time change ever saved, and a saved "09:00", "10:00" or "11:00" showed as 6:00).
// Every hour from 5 am to 9 pm: a plan's own 10:00 or 11:00 can be picked again after a change.
const TIMES = Array.from({ length: 17 }, (_, i) => `${String(i + 5).padStart(2, "0")}:00`);
/** "9:00" → "09:00". */
export const clock2 = (x: string) => (/^\d:\d\d$/.test(x) ? `0${x}` : x);
/** The times to offer: the usual ones plus the schedule's own, in order. */
export const timesWith = (cur: string) => (TIMES.includes(clock2(cur)) || !/^\d\d:\d\d$/.test(clock2(cur)) ? TIMES : [...TIMES, clock2(cur)].sort());

/** The next run after today, as a date. */
function nextRun(v: ScheduleValue, skip: number): Date {
  const [h, m] = v.time.split(":").map(Number) as [number, number];
  const d = new Date(); d.setSeconds(0, 0);
  const at = (x: Date) => { const y = new Date(x); y.setHours(h, m ?? 0, 0, 0); return y; };
  let n = at(d);
  if (v.frequency === "every15") { n = new Date(d); n.setMinutes(Math.ceil((d.getMinutes() + 1) / 15) * 15 + 15 * skip, 0, 0); return n; }
  if (v.frequency === "hourly") { n = new Date(d); n.setHours(d.getHours() + 1 + skip, m ?? 0, 0, 0); return n; }
  if (v.frequency === "every4h" || v.frequency === "every6h") { const step = v.frequency === "every4h" ? 4 : 6; n = at(d); n.setHours(n.getHours() - 24); while (n <= d) n.setHours(n.getHours() + step); n.setHours(n.getHours() + step * skip); return n; }
  if (v.frequency === "daily") { if (n <= d) n.setDate(n.getDate() + 1); n.setDate(n.getDate() + skip); return n; }
  // Monday to Friday.
  if (v.frequency === "weekdays") { const wk = (x: Date) => x.getDay() === 0 || x.getDay() === 6; while (n <= d || wk(n)) n.setDate(n.getDate() + 1); for (let i = 0; i < skip; i++) { do n.setDate(n.getDate() + 1); while (wk(n)); } return n; }
  if (v.frequency === "weekly" || v.frequency === "biweekly") { const w = v.weekday ?? 1; while (n.getDay() !== w || n <= d) n.setDate(n.getDate() + 1); n.setDate(n.getDate() + (v.frequency === "biweekly" ? 14 : 7) * skip); return n; }
  // The 29th to 31st: the last day of a shorter month.
  const month = (k: number) => at(new Date(d.getFullYear(), d.getMonth() + k, Math.min(v.monthDay ?? 1, new Date(d.getFullYear(), d.getMonth() + k + 1, 0).getDate())));
  return month((month(0) <= d ? 1 : 0) + skip);
}
/** The next run to show: the server's own while the schedule is as saved (a skipped run stays skipped after a reload:
 *  worked out here; it said the skipped day was still on; and skipping again lost another one). While a change
 *  is being saved, or without the server's, it's worked out here (a custom repeat shows none). */
export function shownNext(v: ScheduleValue, value: ScheduleValue, served: string | null | undefined, skip: number, now = Date.now()): { at: Date | null; skipped: boolean } {
  const same = JSON.stringify({ ...v, on: true }) === JSON.stringify({ ...value, on: true });
  if (!same || !served || Date.parse(served) < now) return { at: v.frequency === "custom" ? null : nextRun(v, skip), skipped: skip > 0 };
  const at = new Date(served);
  if (skip || !["daily", "weekdays", "weekly", "monthly"].includes(v.frequency)) return { at, skipped: skip > 0 };
  // Later than the coming one by most of a turn: one was skipped (the rest is only a time zone's difference).
  const one = +nextRun(v, 0); return { at, skipped: +at - one > 0.75 * (+nextRun(v, 1) - one) };
}
const fmt = (d: Date, tz?: string) => d.toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric", timeZone: tz });
const nthWord = (n: number) => t("{d}{value2}", { d: n, value2: n === 1 || n === 21 || n === 31 ? "st" : n === 2 || n === 22 ? "nd" : n === 3 || n === 23 ? "rd" : "th" });
const andList = (l: string[]) => (l.length < 2 ? l[0] ?? "" : t("{list} and {last}", { list: l.slice(0, -1).join(", "), last: l[l.length - 1]! }));
const timesOf = (v: ScheduleValue) => (v.times?.length ? v.times : [v.time]).map(clock2);
function customLine(v: ScheduleValue): string {
  const every = v.every ?? 1, time = andList(timesOf(v).map(fmtClock));
  if (v.unit === "day") return every === 1 ? t("Every day {value1}", { value1: time }) : t("Every {n} days {time}", { n: every, time });
  if (v.unit === "week") {
    const d = [...(v.weekdays ?? [1])].sort((a, b) => ((a + 6) % 7) - ((b + 6) % 7));
    const days = d.join() === "1,2,3,4,5" ? t("weekdays") : d.length === 1 ? tx(ONE[d[0]!]!) : andList(d.map((x) => tx(DAYS[x]!)));
    return every === 1 ? (d.join() === "1,2,3,4,5" ? t("Weekdays {value1}", { value1: time }) : t("{day} {time}", { day: d.length === 1 ? tx(FULL[d[0]!]!) : days, time })) : t("Every {n} weeks on {days} {time}", { n: every, days, time });
  }
  const day = v.nth ? (v.nth.n < 0 ? t("last {day}", { day: tx(ONE[v.nth.weekday]!) }) : `${nthWord(v.nth.n)} ${tx(ONE[v.nth.weekday]!)}`)
    : andList([...(v.monthDays ?? [1])].sort((a, b) => (a < 0 ? 99 : a) - (b < 0 ? 99 : b)).map((x) => (x < 0 ? t("last day") : nthWord(x))));
  return every === 1 ? t("Monthly on the {day} {time}", { day, time }) : t("Every {n} months on the {day} {time}", { n: every, day, time });
}
/** "New York time", "Chicago time". */
const zoneName = (tz?: string) => (!tz || tz === "America/New_York" ? t("New York time") : t("{city} time", { city: (tz.split("/").pop() ?? tz).replace(/_/g, " ") }));
export function scheduleLine(v: ScheduleValue): string {
  if (!v.on) return t("Paused");
  if (v.frequency === "custom") return customLine(v);
  if (v.frequency === "every15") return t("Every 15 minutes");
  if (v.frequency === "hourly") return t("Every hour at :{value1}", { value1: (v.time.split(":")[1] ?? "00").padStart(2, "0") });
  if (v.frequency === "every4h") return t("Every 4 hours from {value1}", { value1: fmtClock(v.time) });
  if (v.frequency === "every6h") return t("Every 6 hours from {value1}", { value1: fmtClock(v.time) });
  if (v.frequency === "daily") return t("Every day {value1}", { value1: fmtClock(v.time) });
  if (v.frequency === "weekdays") return t("Weekdays {value1}", { value1: fmtClock(v.time) });
  if (v.frequency === "weekly") return t("{day} {time}", { day: tx(FULL[v.weekday ?? 1]!), time: fmtClock(v.time) });
  // "Add every two weeks".
  if (v.frequency === "biweekly") return t("Every 2 weeks on {day} {time}", { day: tx(ONE[v.weekday ?? 1]!), time: fmtClock(v.time) });
  const d = v.monthDay ?? 1; return t("Monthly on the {d}{value2} at {value3}", { d: d, value2: d === 1 || d === 21 || d === 31 ? "st" : d === 2 || d === 22 ? "nd" : d === 3 || d === 23 ? "rd" : "th", value3: fmtClock(v.time) });
}

export const scheduleKey = (name: string) => `s-${name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "")}`;

export function ScheduleEditor({ name, price, value, onChange, onRunNow, onSkip, readOnly: ro, open: open0 = false, id, inPanel = false, agent, payFrom, onPayFrom, nextAt, tz }: ScheduleProps) {
  const { openArtifact } = useFrame();
  const key = id ?? scheduleKey(name);
  const readOnly = ro || !onChange;
  // Every listed schedule is known to the frame, so its row can open it in the right panel, and the Library's Scheduled tab lists it.
  useEffect(() => { addSchedules([{ id: key, name, price, value, agent, readOnly }]); }, [key, name, price, agent, readOnly]); // eslint-disable-line react-hooks/exhaustive-deps
  const [v, setV] = useState(value);
  useEffect(() => { setV(value); }, [JSON.stringify(value)]); // eslint-disable-line react-hooks/exhaustive-deps
  const [open, setOpen] = useState(open0);
  const [skip, setSkip] = useState(0);
  const [ran, setRan] = useState(false);
  const [pays, setPays] = useState(payFrom?.id ?? "");
  const put = (p: Partial<ScheduleValue>) => {
    const was = v; const n = { ...v, ...p, time: clock2(p.times?.[0] ?? { ...v, ...p }.time) }; setV(n);
    void Promise.resolve(onChange?.(n)).catch(() => setV(was));
  };
  // Every two weeks: which of the two weeks is the server's (it keeps the cycle); unchanged here, its next run is used.
  // A custom repeat's next run is always the server's; while a change is being saved none is shown.
  const [served, setServed] = useState(nextAt);
  useEffect(() => { setServed(nextAt); }, [nextAt]);
  const { at: next, skipped } = useMemo(() => shownNext(v, value, served, skip), [v, skip, value, served]);
  const nextDay = next && fmt(next, served && +next === Date.parse(served) ? tz : undefined);
  const custom = v.frequency === "custom";
  const pickHow = (f: string) => {
    const times = timesOf(v);
    if (f === "days") return put({ frequency: "custom", unit: "week", every: 1, weekdays: v.weekdays?.length ? v.weekdays : [v.weekday ?? 1], monthDays: undefined, nth: undefined, times });
    if (f === "custom") return put({ frequency: "custom", unit: "day", every: 2, weekdays: undefined, monthDays: undefined, nth: undefined, times });
    put({ frequency: f as Frequency, unit: undefined, every: undefined, weekdays: undefined, monthDays: undefined, nth: undefined, times: undefined, weekday: v.weekday ?? v.weekdays?.[0], time: times[0]! });
  };
  const setUnit = (unit: "day" | "week" | "month") => put({ unit, weekdays: unit === "week" ? v.weekdays ?? [v.weekday ?? 1] : undefined, monthDays: unit === "month" ? v.monthDays ?? [1] : undefined, nth: undefined });
  const several = custom && v.unit === "week";
  const setTime = (i: number, x: string | null) => { const l = timesOf(v); if (x === null) l.splice(i, 1); else l[i] = x; put({ times: [...new Set(l)].sort() }); };
  const served_ = (r: unknown) => { const at = (r as { nextAt?: string } | undefined)?.nextAt; if (at) setServed(at); };
  const btn = "flex h-8 cursor-pointer items-center gap-1.5 rounded-full px-3 text-[13px] leading-[18px] font-medium text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover max-lg:h-11";
  return (
    <div data-schedule className="flex flex-col gap-2 border-b border-separator-border py-2.5 last:border-b-0">
      <div className="flex items-center gap-2.5">
        <button type="button" onClick={() => (inPanel ? setOpen(!open) : openArtifact(`schedule:${key}`))} aria-expanded={inPanel ? open : undefined} className="flex min-w-0 flex-1 cursor-pointer flex-col rounded-lg text-start hover:bg-background-secondary-hover/50">
          <span className="truncate text-[14px] leading-5 text-text-primary">{name}</span>
          <span className="truncate text-[13px] leading-[18px] text-text-tertiary">{scheduleLine(v)}{v.on && nextDay ? t(" · next {value1}", { value1: nextDay }) : ""}</span>
        </button>
        {!readOnly && <Switch aria-label={t("{name} on", { name: name })} isSelected={v.on} onChange={(on) => put({ on })} />}
      </div>
      {open && !readOnly && (
        <div className="flex flex-col gap-3 rounded-xl bg-background-primary-default p-3 ring-1 ring-inset ring-border-button-default">
          <select aria-label={t("How often")} value={several && (v.every ?? 1) === 1 ? "days" : v.frequency} onChange={(e) => pickHow(e.target.value)} className="h-9 w-fit rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
            <option value="every15">{t("Every 15 minutes")}</option><option value="hourly">{t("Every hour")}</option><option value="every4h">{t("Every 4 hours")}</option><option value="every6h">{t("Every 6 hours")}</option><option value="daily">{t("Daily")}</option><option value="weekdays">{t("Weekdays")}</option><option value="weekly">{t("Weekly")}</option><option value="days">{t("Several days a week")}</option><option value="biweekly">{t("Every 2 weeks")}</option><option value="monthly">{t("Monthly")}</option>
          </select>
          <div className="flex flex-wrap items-center gap-2">
            {custom && !(several && (v.every ?? 1) === 1) && (
              <span className="flex items-center gap-1.5 text-[14px] text-text-primary">{t("Every")}
                <input type="number" min={1} max={365} aria-label={t("How many")} defaultValue={v.every ?? 1} key={v.every} onBlur={(e) => { const n = Math.floor(+e.target.value); if (n >= 1 && n !== v.every) put({ every: n }); }} className="h-8 w-16 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11" />
                <select aria-label={t("Days, weeks or months")} value={v.unit ?? "day"} onChange={(e) => setUnit(e.target.value as "day" | "week" | "month")} className="h-8 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
                  <option value="day">{t("days")}</option><option value="week">{t("weeks")}</option><option value="month">{t("months")}</option>
                </select>
              </span>
            )}
            {several && (
              <div role="group" aria-label={t("Days")} className="flex gap-1">
                {DAYS.map((d, i) => { const on = (v.weekdays ?? []).includes(i); return <button key={d} type="button" aria-label={tx(ONE[i]!)} aria-pressed={on} onClick={() => { const l = on ? (v.weekdays ?? []).filter((x) => x !== i) : [...(v.weekdays ?? []), i].sort(); if (l.length) put({ weekdays: l }); }}
                  className={cx("size-8 cursor-pointer rounded-full text-[12px] font-medium max-lg:size-10", on ? "bg-accent-500 text-white" : "bg-background-secondary-default text-text-secondary hover:bg-background-secondary-hover")}>{tx(d)[0]}</button>; })}
              </div>
            )}
            {custom && v.unit === "month" && (
              <select aria-label={t("Day of the month")} value={v.nth ? "nth" : (v.monthDays?.length ?? 0) > 1 ? "many" : String(v.monthDays?.[0] ?? 1)} onChange={(e) => { const n = +e.target.value; if (n) put({ monthDays: [n], nth: undefined }); }} className="h-8 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
                {v.nth && <option value="nth">{v.nth.n < 0 ? t("last {day}", { day: tx(ONE[v.nth.weekday]!) }) : `${nthWord(v.nth.n)} ${tx(ONE[v.nth.weekday]!)}`}</option>}
                {(v.monthDays?.length ?? 0) > 1 && <option value="many">{andList(v.monthDays!.map((x) => (x < 0 ? t("last day") : nthWord(x))))}</option>}
                {Array.from({ length: 31 }, (_, i) => <option key={i} value={i + 1}>{nthWord(i + 1)}</option>)}
                <option value="-1">{t("last day")}</option>
              </select>
            )}
            {(v.frequency === "weekly" || v.frequency === "biweekly") && (
              <div role="radiogroup" aria-label={t("Day")} className="flex gap-1">
                {DAYS.map((d, i) => <button key={d} type="button" role="radio" aria-checked={(v.weekday ?? 1) === i} onClick={() => put({ weekday: i })}
                  className={cx("size-8 cursor-pointer rounded-full text-[12px] font-medium max-lg:size-10", (v.weekday ?? 1) === i ? "bg-accent-500 text-white" : "bg-background-secondary-default text-text-secondary hover:bg-background-secondary-hover")}>{tx(d)[0]}</button>)}
              </div>
            )}
            {v.frequency === "monthly" && (
              <DatePicker aria-label={t("Day of the month")} defaultValue={dateOfMonth(v.monthDay ?? 1)} onChange={(d) => d && put({ monthDay: d.day })} />
            )}
            {(v.frequency === "daily" || v.frequency === "weekdays" || v.frequency === "weekly" || v.frequency === "biweekly" || v.frequency === "monthly") && <select aria-label={t("Time")} value={clock2(v.time)} onChange={(e) => put({ time: e.target.value })} className="h-8 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
              {timesWith(v.time).map((t) => <option key={t} value={t}>{fmtClock(t)}</option>)}
            </select>}
            {custom && timesOf(v).map((x, i, all) => (
              <span key={i} className="flex items-center gap-1">
                <select aria-label={t("Time")} value={x} onChange={(e) => setTime(i, e.target.value)} className="h-8 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
                  {timesWith(x).map((k) => <option key={k} value={k}>{fmtClock(k)}</option>)}
                </select>
                {all.length > 1 && <button type="button" aria-label={t("Remove {time}", { time: fmtClock(x) })} title={t("Remove {time}", { time: fmtClock(x) })} onClick={() => setTime(i, null)} className="size-6 cursor-pointer rounded-full text-text-tertiary hover:bg-background-secondary-hover">×</button>}
              </span>
            ))}
            {custom && <button type="button" className={btn} onClick={() => { const l = timesOf(v); const free = TIMES.find((x) => x > l[l.length - 1]!) ?? TIMES.find((x) => !l.includes(x)); if (free) setTime(l.length, free); }}>{t("Add a time")}</button>}
            <span className="text-[13px] text-text-tertiary">{zoneName(tz)}</span>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {onRunNow && <button type="button" className={btn} onClick={() => { void Promise.resolve(onRunNow()).then(() => setRan(true)).catch(() => setRan(false)); }}>{ran ? t("Started") : t("Run now")}{price && !ran && <span {...priceLine(price)} className="font-normal text-text-tertiary tabular-nums">{price}</span>}</button>}
            {onSkip && (!skipped ? <button type="button" className={btn} onClick={() => { void onSkip(false).then((r) => { served_(r); setSkip(1); }).catch(() => {}); }}>{t("Skip next")}</button>
              : <button type="button" className={btn} onClick={() => { void onSkip(true).then((r) => { served_(r); setSkip(0); }).catch(() => {}); }}>{t("Undo skip")}</button>)}
            <span className="text-[13px] text-text-tertiary">{v.on ? nextDay && t("Next: {value1}{value2}", { value1: nextDay, value2: skipped ? t(" (one skipped)") : "" }) : t("Paused: nothing runs")}</span>
          </div>
          {payFrom && onPayFrom && (
            <label className="flex flex-wrap items-center gap-2 text-[13px] text-text-tertiary">{t("Pays from")}
              <select aria-label={t("Pays from")} value={pays} onChange={(e) => { setPays(e.target.value); onPayFrom(e.target.value || null); }} className="h-8 rounded-lg bg-background-secondary-default px-2 text-[14px] text-text-primary outline-none ring-1 ring-inset ring-border-button-default max-lg:h-11">
                <option value="">{t("Whoever set it up")}</option>
                {payFrom.options.map((o) => <option key={o.id} value={o.id}>{o.name === "Everything else" ? t("The wallet") : t("{value1} budget", { value1: o.name })}</option>)}
              </select>
            </label>
          )}
        </div>
      )}
    </div>
  );
}

function dateOfMonth(day: number): CalendarDate {
  const t = today(getLocalTimeZone());
  return t.set({ day });
}

const WEEKDAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
/** A schedule said in words ("Mondays 8:00", "Every day 5:30", "Every other Monday 9:00") → the editor's value. */
export function scheduleFrom(when: string, paused?: boolean): ScheduleValue {
  const time = when.match(/(\d{1,2}:\d{2})/)?.[1] ?? "8:00";
  const day = WEEKDAYS.findIndex((d) => when.toLowerCase().includes(d));
  const frequency: Frequency = /15 min/i.test(when) ? "every15" : /every hour|hourly/i.test(when) ? "hourly" : /every 4 hours/i.test(when) ? "every4h" : /every 6 hours/i.test(when) ? "every6h" : /every (2|two) weeks?|every other|fortnight|biweekly/i.test(when) ? "biweekly" : /weekday/i.test(when) ? "weekdays" : /every day|daily|night/i.test(when) ? "daily" : /month|1st of/i.test(when) ? "monthly" : "weekly";
  return { frequency, weekday: day >= 0 ? day : 1, monthDay: 1, time, on: !paused };
}
