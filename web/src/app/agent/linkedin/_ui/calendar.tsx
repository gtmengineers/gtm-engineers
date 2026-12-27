"use client";
import { msg, t, tx } from "@/lib/i18n";
// LinkedIn's calendar: days across, each post a card on its day, today
// marked, an empty posting day offers "Add post", and drafts with no day sit in their own lane. Built from the kit's
// tokens (BoardUI has no calendar view, only a date picker); the same cards as the demo week. One component for the
// week panel (one week; two when widened) and the header's Calendar view (two weeks), demo and real company alike.
import { RiAddLine, RiArrowLeftSLine, RiArrowRightSLine } from "@remixicon/react";
import { Status } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";

export type CalPost = { id: string; day?: string; time: string; title: string; who: string; photo?: string | null; page?: boolean; format: string; status: string; why?: string };
export type CalSlot = { weekday: number; time: string; label?: string; account?: string };

const DOW = [msg("Sun"), msg("Mon"), msg("Tue"), msg("Wed"), msg("Thu"), msg("Fri"), msg("Sat")];
/** A local date as YYYY-MM-DD. */
export const dayKey = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
/** Monday of the week a date is in. */
export function mondayOf(d: Date): Date { const x = new Date(d); x.setHours(0, 0, 0, 0); x.setDate(x.getDate() - ((x.getDay() + 6) % 7)); return x; }
const addDays = (d: Date, n: number) => { const x = new Date(d); x.setDate(x.getDate() + n); return x; };
const md = (d: Date) => d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
/** "Dec 14 – 20", or "Dec 28 – Jan 3". */
export function rangeLabel(start: Date, days: number): string {
  const end = addDays(start, days - 1);
  return start.getMonth() === end.getMonth() ? `${md(start)} – ${end.getDate()}` : `${md(start)} – ${md(end)}`;
}
/** The viewer's time zone as a place ("Kolkata", "New York"). */
export const zonePlace = () => { try { return (Intl.DateTimeFormat().resolvedOptions().timeZone.split("/").pop() ?? "").replace(/_/g, " ").replace(/^Calcutta$/, "Kolkata"); } catch { return ""; } };

function Face({ p }: { p: CalPost }) {
  // eslint-disable-next-line @next/next/no-img-element
  if (p.photo) return <img src={p.photo} alt="" className="size-5 shrink-0 rounded-full object-cover" />;
  return <span aria-hidden className={cx("flex size-5 shrink-0 items-center justify-center text-[10px] font-bold", p.page ? "rounded bg-[#1e2a5a] text-white" : "rounded-full bg-[#dbe7f3] text-[#0a66c2]")}>{(p.who || "?").slice(0, 1).toUpperCase()}</span>;
}

/** A post on its day. Compact (the narrow panel): time, title, status. Full: who, title, time · format, status. */
function Chip({ p, compact, onOpen }: { p: CalPost; compact?: boolean; onOpen: () => void }) {
  return (
    <button type="button" onClick={onOpen} title={`${p.title} · ${p.who}, ${p.time}${p.why ? t(" · why: {why}", { why: p.why }) : ""}`}
      className={cx("group flex w-full min-w-0 cursor-pointer flex-col gap-1 rounded-xl bg-background-primary-default text-start", compact ? "p-1" : "p-2", " shadow-xs ring-1 ring-separator-border transition-shadow hover:shadow-md focus-visible:outline-2 focus-visible:outline-accent-500")}>
      {compact ? (
        <>
          <span className="truncate text-caption-1-regular text-text-tertiary tabular-nums">{p.time.replace(/:00(?= [AP]M)/, "").replace(/ ([AP])M$/, (_, x: string) => x.toLowerCase())}</span>
          <span className="line-clamp-4 text-caption-1-medium text-text-primary [overflow-wrap:anywhere]">{p.title}</span>
          <span className="line-clamp-2 text-caption-1-regular text-text-tertiary">{tx(p.status)}</span>
        </>
      ) : (
        <>
          <span className="flex min-w-0 items-center gap-1.5 text-body-2-regular text-text-tertiary"><Face p={p} /><span className="truncate">{p.who}</span></span>
          <span className="line-clamp-3 text-body-2-medium text-text-primary">{p.title}</span>
          <span className="text-caption-1-regular text-text-tertiary tabular-nums">{p.time} · {tx(p.format)}</span>
          <Status size="sm" className="max-w-full self-start truncate">{tx(p.status)}</Status>
        </>
      )}
    </button>
  );
}

/** Step a week back, to this week, a week on. */
export function WeekNav({ start, onMove, label }: { start: Date; onMove: (d: Date) => void; label: string }) {
  const btn = "flex size-9 cursor-pointer items-center justify-center rounded-full text-foreground-icon-secondary hover:bg-background-tertiary-default max-lg:size-11";
  const thisWeek = dayKey(mondayOf(new Date())) === dayKey(start);
  return (
    <div className="flex items-center gap-1">
      <button type="button" aria-label={t("Week before")} className={btn} onClick={() => onMove(addDays(start, -7))}><RiArrowLeftSLine className="size-5" aria-hidden /></button>
      <span className="min-w-28 text-center text-body-medium text-text-primary tabular-nums">{label}</span>
      <button type="button" aria-label={t("Week after")} className={btn} onClick={() => onMove(addDays(start, 7))}><RiArrowRightSLine className="size-5" aria-hidden /></button>
      {!thisWeek && <button type="button" className="ms-1 flex h-9 cursor-pointer items-center rounded-full px-3 text-body-2-medium text-text-secondary hover:bg-background-tertiary-default max-lg:h-11" onClick={() => onMove(mondayOf(new Date()))}>{t("This week")}</button>}
    </div>
  );
}

/** The calendar: `days` (7 or 14) from `start` (a Monday), posts on their day, Add post on an empty posting day. */
export function PostCalendar({ start, days, posts, drafts = [], slots = [], compact, onOpen, onAdd }: {
  start: Date; days: number; posts: CalPost[]; drafts?: CalPost[]; slots?: CalSlot[]; compact?: boolean;
  onOpen: (id: string) => void; onAdd?: (day: string, slot?: CalSlot) => void;
}) {
  const today = dayKey(new Date());
  const list = Array.from({ length: days }, (_, i) => addDays(start, i));
  const lane = !compact && drafts.length > 0;
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <div className="flex min-w-0 gap-3">
        <div className={cx("grid min-w-0 flex-1 gap-1.5", compact ? "grid-cols-[repeat(5,minmax(0,1fr))_repeat(2,minmax(0,0.4fr))]" : "grid-cols-7")}>
          {list.slice(0, 7).map((d) => <span key={d.getDay()} className="px-1 text-caption-1-medium text-text-tertiary">{tx(DOW[d.getDay()])}</span>)}
          {list.map((d) => {
            const k = dayKey(d); const mine = posts.filter((p) => p.day === k).sort((a, b) => a.time.localeCompare(b.time));
            const future = k >= today; const isToday = k === today;
            const free = future ? slots.filter((s) => s.weekday === d.getDay()).filter((s) => !mine.some((p) => p.time === s.label)) : [];
            return (
              <div key={k} className={cx("group/day flex min-w-0 flex-col gap-1.5 rounded-2xl p-1.5", compact ? "min-h-28" : "min-h-36", isToday ? "bg-accent-500/6 ring-1 ring-accent-500/30" : "bg-background-secondary-default ring-1 ring-separator-border", !future && !isToday && "opacity-80")}>
                <span className={cx("px-1 text-body-2-medium tabular-nums", isToday ? "text-accent-600" : "text-text-secondary")}>{d.getDate() === 1 || k === dayKey(start) ? md(d) : d.getDate()}{isToday && <span className="sr-only"> {t("(today)")}</span>}</span>
                {mine.map((p) => <Chip key={p.id} p={p} compact={compact} onOpen={() => onOpen(p.id)} />)}
                {onAdd && free.slice(0, mine.length ? 1 : 2).map((s, i) => (
                  <button key={i} type="button" onClick={() => onAdd(k, s)} title={t("Add a post {value1} {value2}", { value1: tx(DOW[d.getDay()]!), value2: s.label ?? s.time })}
                    className="flex min-h-9 cursor-pointer items-center justify-center gap-1 rounded-xl border border-dashed border-separator-border text-caption-1-regular text-text-tertiary hover:bg-background-tertiary-default hover:text-text-secondary max-lg:min-h-11">
                    <RiAddLine className="size-3.5 shrink-0" aria-hidden />{compact ? s.label ?? t("Add") : t("Add post · {value1}", { value1: s.label ?? s.time })}
                  </button>
                ))}
                {onAdd && future && !free.length && (
                  <button type="button" onClick={() => onAdd(k)} aria-label={t("Add a post on {value1}", { value1: md(d) })}
                    className="mt-auto flex min-h-8 cursor-pointer items-center justify-center rounded-xl text-text-tertiary opacity-0 transition-opacity group-hover/day:opacity-100 focus-visible:opacity-100 hover:bg-background-tertiary-default max-lg:opacity-100">
                    <RiAddLine className="size-4" aria-hidden />
                  </button>
                )}
              </div>
            );
          })}
        </div>
        {lane && (
          <aside className="flex w-56 shrink-0 flex-col gap-1.5 rounded-2xl bg-background-secondary-default p-1.5">
            <span className="px-1 text-body-2-medium text-text-secondary">{t("Drafts")}<span className="text-text-tertiary">{drafts.length}</span></span>
            {drafts.map((p) => <Chip key={p.id} p={{ ...p, time: t("No day yet") }} onOpen={() => onOpen(p.id)} />)}
          </aside>
        )}
      </div>
      {compact && drafts.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <span className="px-1 text-body-2-medium text-text-secondary">{t("Drafts")}<span className="text-text-tertiary">{t("{value1} · no day yet", { value1: drafts.length })}</span></span>
          <div className="grid grid-cols-2 gap-1.5">{drafts.map((p) => <Chip key={p.id} p={{ ...p, time: t("No day yet") }} compact onOpen={() => onOpen(p.id)} />)}</div>
        </div>
      )}
    </div>
  );
}
