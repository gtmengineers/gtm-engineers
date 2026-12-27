"use client";
// Settings › Notifications: which kinds of suggestion the agents may make (a switch each, grouped by agent),
// quiet hours (no Mac notifications then; the cards still come), when the morning brief is made, weekends, a pause,
// known changes and which AI writes. Reads
// chief.suggestionPrefs; each change saves at once (chief.suggestionsMute / suggestionsQuiet / suggestionsBrief).
import { useState } from "react";
import { runAction, useView } from "@/components/agent-ui/kit";
import { LiveStatus } from "@/components/agent-ui/kit/a11y";
import { cx } from "@/components/agent-ui/utils/cx";
import type { KnownChange, SuggestionPrefs, SuggestionPrefsMore } from "@/contracts/frame";
import { localeTag, msg, t, tx } from "@/lib/i18n";
import { fmtDay } from "@/lib/dates";
import { AGENTS } from "./registry";
import { Group, Row, Toggle } from "./ui";
import { Button } from "@/components/agent-ui/base/buttons/button";

/** What each kind of card is about, in a marketer's words (kinds from crates/areas/src/b/suggest.rs KINDS). */
export const KIND_LABEL: Record<string, string> = {
  "search.rankDrop": msg("A keyword falls in rank"),
  "search.nearPage1": msg("A keyword is close to page 1"),
  "outbound.replyWaiting": msg("A reply is waiting"),
  "outbound.underPlan": msg("Sending is behind plan"),
  "outbound.mailboxCap": msg("A mailbox hits its daily cap"),
  "abm.pricingVisits": msg("An account visits your pricing page"),
  "abm.stageUp": msg("An account moves up a stage"),
  "abm.noTouch": msg("An account hasn't been touched in a while"),
  "abm.findEmails": msg("People at an account have no email"),
  "abm.emailSetup": msg("Email finding isn't set up"),
  "linkedin.hotPost": msg("A post does better than usual"),
  "linkedin.nothingScheduled": msg("Nothing is scheduled to post"),
  "pr.competitorChanges": msg("A competitor changes their site"),
  "ads.competitorAds": msg("A competitor runs new ads"),
  "chief.together": msg("Several agents see the same account"),
};
const inputCls = "h-9 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring disabled:opacity-50";
const HOURS = Array.from({ length: 24 }, (_, h) => h);
const hourName = (h: number) => new Date(2000, 0, 1, h).toLocaleTimeString(localeTag(), { hour: "numeric", minute: "2-digit" });

export function Notifications() {
  const v = useView("chief.suggestionPrefs");
  const p = v.data?.summary as SuggestionPrefs | undefined;
  // Local copies so a switch moves at once; the view catches up after each save.
  const [mine, setMine] = useState<Partial<Omit<SuggestionPrefs, "kinds">> & { muted?: Record<string, boolean>; briefLast?: string }>({});
  const [say, setSay] = useState("");
  const [err, setErr] = useState("");
  if (v.error && !p) return <Group><Row label={t("Couldn't load your notification settings")} sub={t("Close Settings and open it again")} /></Group>;
  if (!p) return <div className="h-40 animate-pulse rounded-2xl bg-background-primary-default motion-reduce:animate-none" role="status" aria-label={t("Loading")} />;

  const save = async (fn: () => Promise<unknown>, undo: () => void) => {
    setSay(""); setErr("");
    try { await fn(); setSay(t("Saved")); v.refetch?.(); }
    catch (e) { undo(); setErr(e instanceof Error && e.message ? e.message : t("Didn't save. Try again.")); }
  };
  const muted = (k: string) => mine.muted?.[k] ?? p.kinds.find((x) => x.kind === k)?.muted ?? false;
  const setMuted = (k: string, off: boolean) => {
    const was = muted(k);
    setMine((m) => ({ ...m, muted: { ...m.muted, [k]: off } }));
    void save(() => runAction("chief.suggestionsMute", { kind: k, on: off }), () => setMine((m) => ({ ...m, muted: { ...m.muted, [k]: was } })));
  };

  const from = mine.quietFrom !== undefined ? mine.quietFrom : p.quietFrom;
  const to = mine.quietTo !== undefined ? mine.quietTo : p.quietTo;
  const quietOn = from !== null && to !== null;
  const setQuiet = (f: number | null, tt: number | null) => {
    const was = { quietFrom: from, quietTo: to };
    setMine((m) => ({ ...m, quietFrom: f, quietTo: tt }));
    void save(() => runAction("chief.suggestionsQuiet", { from: f, to: tt }), () => setMine((m) => ({ ...m, ...was })));
  };

  const brief = mine.briefAt ?? p.briefAt;
  const briefOn = brief !== "off";
  // Turned off and on again: back to the time it had.
  const lastBrief = mine.briefLast ?? (briefOn ? brief : "09:00");
  const setBrief = (at: string) => {
    const was = brief;
    setMine((m) => ({ ...m, briefAt: at, briefLast: at === "off" ? (briefOn ? brief : m.briefLast) : at }));
    void save(() => runAction("chief.suggestionsBrief", { at }), () => setMine((m) => ({ ...m, briefAt: was })));
  };

  // The kinds by agent, in the agents' order.
  const byAgent = AGENTS.map((a) => ({ a, kinds: p.kinds.filter((k) => k.agent === a.key) })).filter((g) => g.kinds.length);

  return (
    <>
      <Group title={t("Morning brief")}>
        <Row label={t("Morning brief")} sub={t("What happened, what needs you and what your agents do today, once a day")}>
          <Toggle label={t("Morning brief")} on={briefOn} onChange={(on) => setBrief(on ? lastBrief : "off")} />
        </Row>
        {briefOn && (
          <Row label={t("Morning brief at")} sub={t("Your company's time zone · the first time your computer is on after this")}>
            <input type="time" step={900} aria-label={t("Morning brief at")} defaultValue={brief} key={brief}
              onBlur={(e) => { const at = e.target.value; if (/^\d\d:\d\d$/.test(at) && at !== brief) setBrief(at); }}
              className={cx(inputCls, "w-32")} />
          </Row>
        )}
      </Group>

      <Group title={t("Quiet hours")}>
        <Row label={t("Quiet hours")} sub={t("No notifications then. Cards still wait for you in the app.")}>
          <Toggle label={t("Quiet hours")} on={quietOn} onChange={(on) => setQuiet(on ? 20 : null, on ? 8 : null)} />
        </Row>
        {quietOn && (
          <Row label={t("From")} sub={t("Your company's time zone")}>
            <span className="flex flex-wrap items-center gap-2">
              <select aria-label={t("Quiet from")} value={from ?? 20} onChange={(e) => setQuiet(Number(e.target.value), to)} className={inputCls}>
                {HOURS.map((h) => <option key={h} value={h}>{hourName(h)}</option>)}
              </select>
              <span className="text-body-2-regular text-text-secondary">{t("to")}</span>
              <select aria-label={t("Quiet until")} value={to ?? 8} onChange={(e) => setQuiet(from, Number(e.target.value))} className={inputCls}>
                {HOURS.map((h) => <option key={h} value={h}>{hourName(h)}</option>)}
              </select>
            </span>
          </Row>
        )}
      </Group>

      <MoreQuiet p={p} save={save} />

      {/* What each agent may suggest: a switch per kind of card (off = that kind never shows). */}
      {byAgent.map(({ a, kinds }) => (
        <Group key={a.key} title={t("{agent} suggests when", { agent: tx(a.name) })}>
          {kinds.map((k) => {
            const label = KIND_LABEL[k.kind] ? tx(KIND_LABEL[k.kind]!) : k.kind;
            return <Row key={k.kind} label={tx(label)}><Toggle label={tx(label)} on={!muted(k.kind)} onChange={(on) => setMuted(k.kind, !on)} /></Row>;
          })}
        </Group>
      ))}
      <LiveStatus className="px-1 text-body-2-regular text-text-tertiary">{tx(say)}</LiveStatus>
      <LiveStatus assertive className="px-1 text-body-2-regular text-text-secondary">{tx(err)}</LiveStatus>
    </>
  );
}

const WRITERS: [SuggestionPrefsMore["writer"], string][] = [["auto", msg("Auto")], ["claude", "Claude"], ["codex", "ChatGPT"]];
const QUIET_BTN = "inline-flex h-8 shrink-0 cursor-pointer items-center rounded-lg px-2 text-body-2-medium text-text-secondary outline-none hover:bg-background-secondary-hover hover:text-text-primary focus-visible:ring-2 focus-visible:ring-border-focus-ring disabled:cursor-default disabled:opacity-50";
const dayName = (iso: string) => { const d = Date.parse(`${iso}T12:00:00`); return Number.isNaN(d) ? iso : fmtDay(d); };

/** Weekends, urgent ones breaking through, a pause for today, known changes (a launch, a site move, a holiday: changes
 *  then aren't news) and which AI writes the agents' words. */
function MoreQuiet({ p, save }: { p: SuggestionPrefs; save: (fn: () => Promise<unknown>, undo: () => void) => Promise<void> }) {
  const [m, setM] = useState<Partial<SuggestionPrefsMore>>({});
  const val = <K extends keyof SuggestionPrefsMore>(k: K, d: SuggestionPrefsMore[K]): SuggestionPrefsMore[K] => (m[k] !== undefined ? m[k] : p[k] !== undefined ? p[k] : d) as SuggestionPrefsMore[K];
  const set = <K extends keyof SuggestionPrefsMore>(k: K, v: SuggestionPrefsMore[K]) => {
    const was = m[k];
    setM((x) => ({ ...x, [k]: v }));
    void save(() => runAction("chief.suggestionPrefsSet", { [k]: v }), () => setM((x) => ({ ...x, [k]: was })));
  };
  const paused = val("pausedUntil", null);
  const pausedOn = !!paused && Date.parse(paused) > Date.now();
  const pause = () => void save(async () => { const r = await runAction("chief.pauseToday", {}); setM((x) => ({ ...x, pausedUntil: r.until })); }, () => {});
  const changes = val("knownChanges", []);
  const [draft, setDraft] = useState<KnownChange>({ from: "", to: "", label: "" });
  const canAdd = !!draft.from && !!draft.label.trim() && (!draft.to || draft.to >= draft.from);
  const writer = val("writer", "auto");
  return (
    <>
      <Group title={t("When I speak up")}>
        <Row label={t("Weekends off")} sub={t("Saturday and Sunday wait for Monday's brief")}>
          <Toggle label={t("Weekends off")} on={val("weekendsOff", true)} onChange={(on) => set("weekendsOff", on)} />
        </Row>
        <Row label={t("Urgent can break through")} sub={t("A hot account or a page out of Google still notifies in quiet hours")}>
          <Toggle label={t("Urgent can break through")} on={val("urgentBreaksThrough", false)} onChange={(on) => set("urgentBreaksThrough", on)} />
        </Row>
        <Row label={t("Pause suggestions for today")} sub={pausedOn ? t("Paused until {time}", { time: new Date(paused!).toLocaleString(localeTag(), { weekday: "short", hour: "numeric", minute: "2-digit" }) }) : t("Nothing new until tomorrow morning. The agents keep checking.")}>
          {pausedOn ? <button type="button" className={QUIET_BTN} onClick={() => set("pausedUntil", null)}>{t("Resume suggestions")}</button>
            : <Button size="small" variant="secondary" onClick={pause}>{t("Pause for today")}</Button>}
        </Row>
      </Group>

      <Group title={t("Known changes")}>
        {changes.map((c, i) => (
          <Row key={`${c.from}-${i}`} label={tx(c.label)} sub={c.to && c.to !== c.from ? `${dayName(c.from)} – ${dayName(c.to)}` : dayName(c.from)}>
            <button type="button" className={QUIET_BTN} aria-label={t("Remove {label}", { label: c.label })} onClick={() => set("knownChanges", changes.filter((_, j) => j !== i))}>{t("Remove")}</button>
          </Row>
        ))}
        <Row label={t("Add a known change")} sub={t("A launch, a site move, a holiday: dips and spikes then aren't news")}>
          <span className="flex flex-wrap items-center gap-2">
            <input type="text" placeholder={t("Launch")} aria-label={t("What changes")} value={draft.label} onChange={(e) => setDraft({ ...draft, label: e.target.value })} className={cx(inputCls, "w-32")} />
            <input type="date" aria-label={t("From")} value={draft.from} onChange={(e) => setDraft({ ...draft, from: e.target.value })} className={inputCls} />
            <span className="text-body-2-regular text-text-secondary">{t("to")}</span>
            <input type="date" aria-label={t("Until")} value={draft.to} min={draft.from || undefined} onChange={(e) => setDraft({ ...draft, to: e.target.value })} className={inputCls} />
            <Button size="small" variant="secondary" disabled={!canAdd} onClick={() => { set("knownChanges", [...changes, { ...draft, label: draft.label.trim(), to: draft.to || draft.from }]); setDraft({ from: "", to: "", label: "" }); }}>{t("Add change")}</Button>
          </span>
        </Row>
      </Group>

      <Group title={t("Who writes the words")}>
        <Row label={t("Which AI writes")} sub={t("Your own plan writes each message; numbers are checked first")}>
          <select aria-label={t("Which AI writes")} value={writer} onChange={(e) => set("writer", e.target.value as SuggestionPrefsMore["writer"])} className={inputCls}>
            {WRITERS.map(([k, name]) => <option key={k} value={k}>{tx(name)}</option>)}
          </select>
        </Row>
      </Group>
    </>
  );
}
