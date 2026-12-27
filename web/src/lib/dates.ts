// Dates and times as US customers read them: "Nov 13", "Nov 13, 2026", "Fri, Nov 13", "3:05 PM" (12-hour).
// Every shared date helper in the app goes through these; one-off call sites use LOCALE. In another language
// (lib/i18n) they follow its conventions ("13. Nov. 2026", "15:05" in German); English output is unchanged.
import { getLang, localeTag, onLangChange } from "./i18n";
export let LOCALE = localeTag();
onLangChange(() => { LOCALE = localeTag(); });
const en = () => getLang() === "en" || getLang() === "xx";
type D = string | number | Date;
const at = (d: D) => (d instanceof Date ? d : new Date(d));
const utc = (o: { utc?: boolean }) => (o.utc ? { timeZone: "UTC" } : {});

/** "Nov 13" */
export const fmtDay = (d: D, o: { utc?: boolean; year?: boolean } = {}) => at(d).toLocaleDateString(LOCALE, { month: "short", day: "numeric", ...(o.year ? { year: "numeric" } : {}), ...utc(o) });
/** "Nov 13, 2026" */
export const fmtDate = (d: D, o: { utc?: boolean } = {}) => fmtDay(d, { ...o, year: true });
/** "Fri, Nov 13" */
export const fmtWeekday = (d: D, o: { utc?: boolean } = {}) => at(d).toLocaleDateString(LOCALE, { weekday: "short", month: "short", day: "numeric", ...utc(o) });
/** "3:05 PM" */
export const fmtTime = (d: D, o: { utc?: boolean } = {}) => at(d).toLocaleTimeString(LOCALE, { hour: "numeric", minute: "2-digit", ...utc(o) });
/** "Nov 13, 3:05 PM" */
export const fmtDayTime = (d: D, o: { utc?: boolean } = {}) => at(d).toLocaleString(LOCALE, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit", ...utc(o) });
/** "Fri, Nov 13, 3:05 PM" */
export const fmtWeekdayTime = (d: D, o: { utc?: boolean } = {}) => at(d).toLocaleString(LOCALE, { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit", ...utc(o) });
/** A stored "HH:MM" (24-hour, e.g. "14:30") as "2:30 PM". Anything else comes back as is. */
export function fmtClock(t: string) {
  const m = /^(\d{1,2}):(\d{2})$/.exec(String(t ?? "").trim()); if (!m) return t;
  const h = Number(m[1]), mm = m[2]!; if (h > 23) return t;
  if (!en()) return new Date(2000, 0, 1, h, Number(mm)).toLocaleTimeString(LOCALE, { hour: "numeric", minute: "2-digit" });
  return `${h % 12 || 12}:${mm} ${h < 12 ? "AM" : "PM"}`;
}
/** An hour 0–23 as "9 AM" / "2 PM". */
export const fmtHour = (h: number) => (en() ? `${h % 12 || 12} ${h < 12 ? "AM" : "PM"}` : new Date(2000, 0, 1, h).toLocaleTimeString(LOCALE, { hour: "numeric" }));
