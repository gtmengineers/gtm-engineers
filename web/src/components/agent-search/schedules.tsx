"use client";
import { msg, t, tx } from "@/lib/i18n";

// Search's schedules as controls: each with when it runs, on/off, Run now (with its price), Skip next and
// Change the day. Live: the workspace's real schedules (/api/schedules). Demo: the two weekly Search checks, kept in
// this browser.
import { useCallback, useEffect, useState } from "react";
import { ScheduleEditor, type ScheduleValue } from "@/components/agent-ui/kit";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { type Cadence, type Every } from "./support";
import { isLive } from "@/lib/mode";
import { cents } from "@/lib/money";

import { live } from "./live";
import { Primary } from "./ui";
/** More in the plan than was said yes to: how many are checked now, how many there are, the price of all of them. */
type More = { now: number; all: number; upTo: number; credits: number; capUsd: number | null };
export type Sched = { key: string; title: string; enabled: boolean; cadence: Cadence; every: Every[]; nextAt: string | null; credits: number; skipNext: boolean; last: { at: string | null; status: string | null }; applies: boolean; covers: string; more?: More };
const DEMO_KEY = "agent-search-demo-schedules";
const DEMO: Sched[] = [
  { key: "search.rank_check", title: msg("Rankings check"), enabled: true, cadence: { every: "week", weekday: 1, time: "06:00" }, every: ["week"], nextAt: null, credits: 0, skipNext: false, last: { at: null, status: null }, applies: true, covers: msg("Your plan's keywords") },
  { key: "search.ai_check", title: msg("AI answers check"), enabled: true, cadence: { every: "week", weekday: 1, time: "07:00" }, every: ["week"], nextAt: null, credits: 0, skipNext: false, last: { at: null, status: null }, applies: true, covers: msg("Your buyers' questions") },
];
const nextOf = (c: Cadence) => { const d = new Date(); const wd = c.weekday ?? 1; d.setDate(d.getDate() + ((wd - d.getDay() + 7) % 7 || 7)); return d.toISOString(); };

/** The Search schedules, live or demo, with the actions that change them. */
export function useSearchSchedules() {
  const [list, setList] = useState<Sched[] | null>(null);
  const [err, setErr] = useState("");
  const [failed, setFailed] = useState(false);
  const load = useCallback(async () => {
    if (!isLive()) {
      let saved: Sched[] | null = null; try { saved = JSON.parse(localStorage.getItem(DEMO_KEY) ?? "null"); } catch { /* none */ }
      setList((saved ?? DEMO).map((x) => ({ ...x, nextAt: x.nextAt ?? nextOf(x.cadence) }))); return;
    }
    const r = await live("search.live.schedules", {}).catch(() => null); const j = r?.body ?? null;
    if (!r?.ok) { setFailed(true); return; }
    setFailed(false); setList(((j?.cards ?? []) as Sched[]).filter((c) => c.key.startsWith("search.") && c.applies));
  }, []);
  useEffect(() => { void load(); }, [load]); // once: changes arrive as data signals, never by polling
  const saveDemo = (next: Sched[]) => { setList(next); try { localStorage.setItem(DEMO_KEY, JSON.stringify(next)); } catch { /* fine */ } };
  const post = async (key: string, body: Record<string, unknown>) => {
    if (!isLive()) {
      const cur = list ?? [];
      saveDemo(cur.map((x) => x.key !== key ? x : {
        ...x, ...(body.enabled !== undefined ? { enabled: !!body.enabled } : {}),
        ...(body.skipNext === true ? { skipNext: true, nextAt: new Date(new Date(x.nextAt ?? nextOf(x.cadence)).getTime() + 7 * 86_400_000).toISOString() } : {}),
        ...(body.skipNext === false && x.skipNext ? { skipNext: false, nextAt: nextOf(x.cadence) } : {}),
        ...(body.cadence ? { cadence: body.cadence as Cadence, nextAt: nextOf(body.cadence as Cadence) } : {}),
        ...(body.run ? { last: { at: new Date().toISOString(), status: "done" } } : {}),
      }));
      return;
    }
    const r = await live("search.live.scheduleSave", { key, body }).catch(() => null);
    const j = r?.body ?? null; if (!r?.ok) setErr(j?.error ?? t("That didn't work. Try again.")); else setErr("");
    await load();
  };
  return { list, err, failed, load, post };
}

/** A Search schedule in the kit's Schedule editor (pattern 5): frequency, day, time, Run now, Skip next, on/off. */
export function ScheduleRow({ c, post, card = false }: { c: Sched; post: (key: string, body: Record<string, unknown>) => Promise<void>; /** On the Work board: a white card like the others. */ card?: boolean }) {
  const price = c.credits ? t("{value1} a run", { value1: cents(c.credits) }) : undefined;
  const value: ScheduleValue = { frequency: c.cadence.every === "night" ? "daily" : /month/.test(c.cadence.every) ? "monthly" : "weekly", weekday: c.cadence.weekday ?? 1, time: c.cadence.time.replace(/^0/, ""), on: c.enabled };
  const toCadence = (v: ScheduleValue): Cadence => ({ ...c.cadence, every: v.frequency === "daily" ? "night" : v.frequency === "monthly" ? "month" : "week", weekday: v.weekday, time: v.time.padStart(5, "0") });
  return (
    <div className={card ? "rounded-xl bg-background-primary-default px-3 shadow-xs" : "rounded-2xl bg-background-secondary-default px-3"}>
      {c.more && <div className="flex flex-wrap items-center justify-between gap-2 border-b border-separator-border py-2.5">
        <span className="text-body-2-regular text-text-secondary">{t("{now} of {all} are checked now.", { now: c.more.now, all: c.more.all })} {c.more.capUsd ? t("All of them: {price} a run, up to {cap} a month", { price: cents(c.more.credits), cap: cents(c.more.capUsd * 100) }) : t("All of them: {price} a run", { price: cents(c.more.credits) })}</span>
        <Primary label={t("Check all {all}", { all: c.more.all })} variant="secondary" title={t("Covers up to {upTo} before it asks again", { upTo: c.more.upTo })} onClick={() => void post(c.key, { checkAll: c.more!.upTo, ...(c.more!.capUsd ? { capUsd: c.more!.capUsd } : {}) })} />
      </div>}
      <ScheduleEditor name={c.title} price={price} value={value} onRunNow={() => void post(c.key, { run: true })}
        onChange={(v) => void post(c.key, v.on !== c.enabled ? { enabled: v.on } : { cadence: toCadence(v) })} />
    </div>
  );
}

export function SchedulesList() {
  const { list, err, failed, load, post } = useSearchSchedules();
  if (failed && !list) return <LoadFailed what={t("your schedules")} onRetry={() => void load()} />;
  if (!list) return <Skeleton rows={2} />;
  return (
    <div className="flex flex-col gap-2">
      {list.map((c) => <ScheduleRow key={c.key} c={c} post={post} />)}
      {!list.length && <p className="px-1 text-body-2-regular text-text-tertiary">{t("No Search schedules yet. They appear once there's something to check.")}</p>}
      {err && <p className="px-1 text-body-2-regular text-text-secondary">{tx(err)}</p>}
    </div>
  );
}
