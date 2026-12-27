"use client";
// Settings › What I watch: every watcher the agents run on data already in, one row each: its rule in words, on/off,
// where it tells you (now, the digest, off), its threshold, how often it would have spoken in the last 90 days with
// sample lines, and whether it was moved to the digest after "Not useful" (with Undo). Under it: what was checked
// lately, and how useful each kind has been. Also: plain words to Chief of staff ("tell me less about rankings").
import { useEffect, useId, useRef, useState } from "react";
import { runAction, useView } from "@/components/agent-ui/kit";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";
import { cx } from "@/components/agent-ui/utils/cx";
import type { AgentKey, SuggestStat, Watcher, WatchLane } from "@/contracts/frame";
import { localeTag, msg, t, tn, tx } from "@/lib/i18n";
import { fmtDay } from "@/lib/dates";
import { AGENTS } from "./registry";
import { KIND_LABEL } from "./notifications";
import { Group, Row, Toggle } from "./ui";

const inputCls = "h-9 rounded-xl bg-background-tertiary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring disabled:opacity-50";
const QUIET = "inline-flex h-8 shrink-0 cursor-pointer items-center rounded-lg px-2 text-body-2-medium text-text-secondary outline-none hover:bg-background-secondary-hover hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring disabled:cursor-default disabled:opacity-50";
const agentName = (k: string) => AGENTS.find((a) => a.key === k)?.name ?? k;
const timeOf = (at: string) => { const d = new Date(at); return Number.isNaN(d.getTime()) ? "" : Date.now() - d.getTime() < 20 * 3600_000 ? d.toLocaleTimeString(localeTag(), { hour: "numeric", minute: "2-digit" }) : fmtDay(d.getTime()); };

/* ------------------------------------------------------------------ steering from Chief's chat */

/** A chat message that asks to change what the agents tell you. */
export function looksLikeSteer(text: string): boolean {
  return /^(please\s+)?(tell me (less|more|fewer)\b|stop telling me\b|only tell me\b|no (more )?notifications\b)/i.test(text.trim());
}
/** Chief of staff's answer: what it said, then each thing it changed. */
export async function steerReply(text: string): Promise<string[]> {
  try {
    const r = await runAction("chief.steer", { text });
    const changed = (r?.changed ?? []).map((c) => `· ${tx(c.what)}`);
    return [tx(r?.said ?? t("Done.")), ...(changed.length ? [changed.join("\n")] : []), ...(changed.length ? [t("You can change it back in Settings › What I watch.")] : [])];
  } catch (e) {
    return [e instanceof Error && e.message ? t("I couldn't change that: {error}", { error: e.message }) : t("I couldn't change that. Try again, or open Settings › What I watch.")];
  }
}

/* ------------------------------------------------------------------ the page */

type Rows<T> = { rows?: T[] } | undefined;
const rowsOf = <T,>(d: unknown): T[] => ((d as Rows<T>)?.rows ?? []);

export function WhatIWatch({ agent: initial }: { agent?: string }) {
  const [agent, setAgent] = useState<string>(initial && AGENTS.some((a) => a.key === initial) ? initial : "");
  const v = useView("chief.watchers", agent ? { agent } : undefined);
  const rows = rowsOf<Watcher>(v.data);
  const [say, setSay] = useState("");
  const [err, setErr] = useState("");
  const save = async (fn: () => Promise<unknown>) => {
    setSay(""); setErr("");
    try { await fn(); setSay(t("Saved")); v.refetch(); }
    catch (e) { setErr(e instanceof Error && e.message ? e.message : t("Didn't save. Try again.")); }
  };
  const byAgent = AGENTS.map((a) => ({ a, list: rows.filter((w) => w.agent === a.key) })).filter((g) => g.list.length);
  return (
    <>
      <div className="flex flex-wrap items-center gap-2 px-1">
        <label className="text-body-2-medium text-text-secondary" htmlFor="watch-agent">{t("Agent")}</label>
        <select id="watch-agent" value={agent} onChange={(e) => setAgent(e.target.value)} className={inputCls}>
          <option value="">{t("All agents")}</option>
          {AGENTS.map((a) => <option key={a.key} value={a.key}>{tx(a.name)}</option>)}
        </select>
      </div>
      {v.error && !rows.length ? <Group><Row label={t("Couldn't load what your agents watch")} sub={t("Close Settings and open it again")} /></Group>
        : !v.data ? <div className="h-40 animate-pulse rounded-2xl bg-background-primary-default motion-reduce:animate-none" role="status" aria-label={t("Loading")} />
        : !rows.length ? <Group><Row label={t("Nothing watched yet")} sub={t("Watchers start when a source is connected")} /></Group>
        : byAgent.map(({ a, list }) => (
          <Group key={a.key} title={tx(a.name)}>
            {list.map((w) => <WatchRow key={w.kind} w={w} save={save} />)}
          </Group>
        ))}
      <LiveStatus className="px-1 text-body-2-regular text-text-tertiary">{tx(say)}</LiveStatus>
      <LiveStatus assertive className="px-1 text-body-2-regular text-text-secondary">{tx(err)}</LiveStatus>
      <Checked />
      <Usefulness watchers={rows} />
    </>
  );
}

const LANES: [WatchLane, string][] = [["now", msg("Tell me now")], ["digest", msg("In the digest")], ["off", msg("Off")]];

function WatchRow({ w, save }: { w: Watcher; save: (fn: () => Promise<unknown>) => Promise<void> }) {
  const [lane, setLane] = useState<WatchLane>(w.on ? w.lane : "off");
  const [value, setValue] = useState(w.threshold ? String(w.threshold.value) : "");
  const [count, setCount] = useState<number | undefined>(w.preview?.count);
  const [samples, setSamples] = useState<{ at: string; line: string }[] | null>(null);
  const [busy, setBusy] = useState(false);
  const id = useId();
  useEffect(() => { setLane(w.on ? w.lane : "off"); setCount(w.preview?.count); if (w.threshold) setValue(String(w.threshold.value)); }, [w.on, w.lane, w.preview?.count, w.threshold?.value]);   // eslint-disable-line react-hooks/exhaustive-deps
  const setTo = (l: WatchLane) => { setLane(l); void save(() => runAction("chief.watcherSet", { kind: w.kind, lane: l, on: l !== "off" })); };
  // A threshold being typed: the 90-day count follows it, saved when the field is left.
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const num = Number(value);
  const valid = w.threshold ? value.trim() !== "" && Number.isFinite(num) && num > 0 : false;
  useEffect(() => {
    if (!w.threshold || !valid || num === w.threshold.value) return;
    clearTimeout(timer.current);
    timer.current = setTimeout(() => { void runAction("chief.watcherPreview", { kind: w.kind, threshold: num }).then((r) => setCount(r.count)).catch(() => {}); }, 400); /* ui-timer: wait for the typing to stop */
    return () => clearTimeout(timer.current);
  }, [num, valid]);   // eslint-disable-line react-hooks/exhaustive-deps
  const preview = async () => {
    if (samples) { setSamples(null); return; }
    setBusy(true);
    try { const r = await runAction("chief.watcherPreview", { kind: w.kind, threshold: valid ? num : undefined }); setCount(r.count); setSamples(r.samples); }
    catch { setSamples([]); } finally { setBusy(false); }
  };
  const label = tx(w.threshold?.label ?? w.title);
  return (
    <div className="flex flex-col gap-2 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
      <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-2">
        <span className="flex min-w-[12rem] flex-1 flex-col">
          <span id={id} className={cx("text-body-regular", lane === "off" ? "text-text-tertiary" : "text-text-primary")}>{label}</span>
          {count !== undefined && <span className="text-body-2-regular text-text-tertiary">{tn(count, "This would have told you once in the last 90 days", "This would have told you {count} times in the last 90 days")}</span>}
        </span>
        <select aria-label={t("Where it tells you: {watcher}", { watcher: label })} value={lane} onChange={(e) => setTo(e.target.value as WatchLane)} className={inputCls} data-hint={t("Where it tells you")}>
          {LANES.map(([l, name]) => <option key={l} value={l}>{tx(name)}</option>)}
        </select>
        <Toggle label={label} on={lane !== "off"} onChange={(on) => setTo(on ? (w.lane === "off" ? "digest" : w.lane) : "off")} />
      </div>
      {w.threshold && (
        <div className="flex flex-wrap items-center gap-2">
          <label className="text-body-2-regular text-text-secondary" htmlFor={`${id}-v`}>{t("Threshold")}</label>
          <input id={`${id}-v`} type="number" min={0} inputMode="decimal" value={value} onChange={(e) => setValue(e.target.value)}
            onBlur={() => { if (valid && num !== w.threshold!.value) void save(() => runAction("chief.watcherSet", { kind: w.kind, threshold: num })); }}
            className={cx(inputCls, "w-24 tabular-nums")} aria-invalid={!valid || undefined} />
          <span className="text-body-2-regular text-text-tertiary">{tx(w.threshold.unit)}</span>
        </div>
      )}
      {w.demoted && lane !== "now" && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="rounded-full bg-background-tertiary-default px-2 py-0.5 text-[12px] leading-4 text-text-secondary">{t("Moved to the digest after 3 \u201cNot useful\u201d")}</span>
          <button type="button" className={QUIET} onClick={() => setTo("now")} data-hint={t("Tell me now again")}>{t("Undo")}</button>
        </div>
      )}
      {w.paused && <p className="text-body-2-regular text-state-warning-text">{tx(w.paused)}</p>}
      <div className="flex flex-wrap items-center gap-1">
        <button type="button" className={cx(QUIET, "-ms-2")} aria-expanded={!!samples} disabled={busy} onClick={() => void preview()}>{samples ? t("Hide examples") : t("Show examples")}</button>
        {w.score.acted + w.score.dismissed > 0 && <span className="text-[12px] text-text-tertiary" data-hint={t("Acted on · dismissed")}>{t("{acted} acted on · {dismissed} dismissed", { acted: w.score.acted, dismissed: w.score.dismissed })}</span>}
      </div>
      {samples && (samples.length ? (
        <ul className="flex flex-col gap-1 rounded-xl bg-background-tertiary-default px-3 py-2">
          {samples.map((s, i) => <li key={i} className="flex gap-2 text-body-2-regular"><span className="shrink-0 text-text-tertiary tabular-nums">{timeOf(s.at)}</span><span className="text-text-secondary">{tx(s.line)}</span></li>)}
        </ul>
      ) : <p className="text-body-2-regular text-text-tertiary">{t("Nothing in the last 90 days at this threshold")}</p>)}
    </div>
  );
}

/** The checked log: every pass, including the ones with nothing worth saying. */
function Checked() {
  const rows = rowsOf<{ at: string; line: string }>(useView("chief.activity").data).slice(0, 12);
  if (!rows.length) return null;
  return (
    <Group title={t("Checked lately")}>
      <ul className="flex flex-col py-1.5 pe-3">
        {rows.map((r, i) => <li key={i} className="flex gap-3 py-1 text-body-2-regular"><span className="w-16 shrink-0 text-text-tertiary tabular-nums">{timeOf(r.at)}</span><span className="text-text-secondary">{tx(r.line)}</span></li>)}
      </ul>
    </Group>
  );
}

/** Per kind: how often it was shown and what happened next. */
function Usefulness({ watchers }: { watchers: Watcher[] }) {
  const [open, setOpen] = useState(false);
  const d = useView("chief.suggestStats").data as { summary?: { kinds?: SuggestStat[] }; kinds?: SuggestStat[] } | undefined;
  const kinds = d?.summary?.kinds ?? d?.kinds ?? [];
  if (!kinds.length) return null;
  const name = (k: string) => (KIND_LABEL[k] ? tx(KIND_LABEL[k]!) : watchers.find((w) => w.kind === k)?.title ? tx(watchers.find((w) => w.kind === k)!.title) : k);
  const pct = (x: number) => `${Math.round((x <= 1 ? x * 100 : x))}%`;
  const cols: [keyof SuggestStat, string, string][] = [["shown", t("Shown"), t("Times it spoke")], ["acted", t("Acted"), t("You used the button or said Already done")], ["dismissed", t("Dismissed"), t("Not useful or Wrong")], ["ignored", t("Ignored"), t("Seen, no answer")], ["expired", t("Expired"), t("Out of date before you saw it")]];
  return (
    <section className="flex flex-col gap-1.5">
      <button type="button" className={cx(QUIET, "w-fit")} aria-expanded={open} onClick={() => setOpen(!open)}>{t("How useful I've been")}</button>
      {open && (
        <div className="overflow-x-auto rounded-2xl bg-background-secondary-default px-3 py-2">
          <table className="w-full text-body-2-regular">
            <thead><tr className="text-start text-text-tertiary">
              <th scope="col" className="py-1.5 pe-3 text-start font-medium">{t("Kind")}</th>
              {cols.map(([k, label, hint]) => <th key={k} scope="col" className="px-2 py-1.5 text-end font-medium" title={hint}>{label}</th>)}
              <th scope="col" className="ps-2 py-1.5 text-end font-medium" title={t("Share of times you acted")}>{t("Acted share")}</th>
            </tr></thead>
            <tbody>
              {kinds.map((k) => (
                <tr key={k.kind} className="border-t border-separator-border">
                  <th scope="row" className="py-1.5 pe-3 text-start font-normal text-text-primary">{name(k.kind)}<span className="block text-[12px] text-text-tertiary">{tx(agentName(k.kind.split(".")[0] as AgentKey))}</span></th>
                  {cols.map(([c]) => <td key={c} className="px-2 py-1.5 text-end tabular-nums text-text-secondary">{k[c] as number}</td>)}
                  <td className={cx("ps-2 py-1.5 text-end tabular-nums", k.actedShare < 0.2 ? "text-state-warning-text" : "text-text-primary")}>{pct(k.actedShare)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </section>
  );
}
