"use client";
// The Chief runs a goal: the one plan card in the Chief's chat (steps in order, who does each, the repeat,
// every cost and the total, the monthly limit, Approve the plan), live as the steps run (each step's state and what it
// made); and the tap-to-answer question that comes before it (choices + Just go).
import { keepPress } from "@/lib/keep-press";
import { plainText } from "@/lib/plain-text";
import { RiArrowRightSLine, RiCheckLine, RiCloseCircleLine, RiLoader4Line, RiTimeLine } from "@remixicon/react";
import { useState } from "react";
import { useRouter } from "next/navigation";
import type { GoalPlan, GoalPlanStep, PlanQuestion, PlanSkip } from "@/contracts/frame";
import { runAction } from "@/components/agent-ui/kit";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { msg, t, tx } from "@/lib/i18n";
import { keepChat } from "./past-chats";
import { autoLine, decideCard } from "./added-tools";
import { planParts, planState, stepTitle, whenShown } from "./plan-words";
import { PlanGoalBox } from "./plan-goal";
import { AgentTag, Card, Primary, Toggle, Warn } from "./ui";

/** A step's note as plain words: its links are already shown as links, so no raw markdown on the card. */
const plainNote = plainText;

const usd = (x: number) => (x > 0 && x < 0.01 ? `$${x.toFixed(3)}` : `$${x.toFixed(2)}`);

/** An amount someone set: "$5", "$2.50". */
const whole = (x: number) => (Number.isInteger(x) ? `$${x}` : usd(x));

/** A step's cost, with its writing when that is billed on the person's AI key. */
const stepCost = (s: GoalPlanStep) => !s.writingUsd ? tx(s.cost)
  : s.costUsd > 0 ? `${tx(s.cost)} + ${t("about {cost} writing on your AI key", { cost: usd(s.writingUsd) })}`
  : t("Writing on your AI key, about {cost}", { cost: usd(s.writingUsd) });

const STEP_STATE: Record<GoalPlanStep["state"], string> = {
  todo: "", running: "Working on it", waiting: "Waits for your yes", done: "Done", failed: "Stopped", skipped: "Skipped",
};

function StepIcon({ s }: { s: GoalPlanStep["state"] }) {
  if (s === "done") return <RiCheckLine className="size-4 text-text-secondary" aria-hidden />;
  if (s === "running") return <RiLoader4Line className="size-4 animate-spin text-text-secondary motion-reduce:animate-none" aria-hidden />;
  if (s === "waiting") return <RiTimeLine className="size-4 text-text-secondary" aria-hidden />;
  if (s === "failed") return <RiCloseCircleLine className="size-4 text-text-secondary" aria-hidden />;
  return null;
}

/** A waiting step's yes or not now, on the plan card (the same Approve as in the agent's chat). */
function StepAsk({ a }: { a: NonNullable<GoalPlanStep["approve"]> }) {
  const [busy, setBusy] = useState<"" | "yes" | "no">("");
  const decide = async (yes: boolean) => {
    setBusy(yes ? "yes" : "no");
    try { await decideCard(a, yes); } catch (e) { toast(t("Didn't go through"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy("");
  };
  if (a.state !== "asked") return a.auto != null ? <span className="text-body-2-regular text-text-secondary">{autoLine(a.auto)}</span> : null;
  return (
    <span className="flex flex-wrap items-center gap-2 pt-1">
      {a.autoNote && <span className="basis-full text-body-2-regular text-text-secondary">{tx(a.autoNote)}</span>}
      {a.changed && <span className="w-full text-body-2-regular text-text-secondary">{tx(a.changed)}</span>}
      <Primary compact label={t("Approve and run")} busy={busy === "yes"} disabled={!!busy} onClick={() => void decide(true)} />
      <Primary compact variant="secondary" label={t("Not now")} busy={busy === "no"} disabled={!!busy} onClick={() => void decide(false)} />
    </span>
  );
}

/** One line of the plan's settings (when, cost, limit, asking): the words on the left, its value or control on the right. */
const LINE = "flex min-h-12 flex-wrap items-center gap-x-4 gap-y-2 border-b border-separator-border py-3 last:border-b-0";

/** What someone did on a card (an amount typed, a step opened), by plan. The chat draws the card anew when its answer is
 *  saved, which put a just-typed amount or answer back and closed the step. */
const kept = new Map<string, unknown>();
function useKept<T>(key: string, first: T): [T, (v: T) => void] {
  const [v, setV] = useState<T>(() => (kept.has(key) ? (kept.get(key) as T) : first));
  return [v, (next) => { kept.set(key, next); setV(next); }];
}

/** Past this many steps the rest fold; steps that are working, waiting or stopped always show. */
const SHOW_STEPS = 12;

/** One step on one line: what it makes first, then who does it and its price. The full instructions open under it. */
function StepRow({ plan, s, live, once }: { plan: string; s: GoalPlanStep; live: boolean; once: boolean }) {
  const router = useRouter();
  const [open, setOpen] = useKept(`${plan}:step:${s.n}`, false);
  const title = stepTitle(s);
  const more = tx(s.what).trim().replace(/[.。]$/, "") !== title;
  const price = s.costUsd + (s.writingUsd ?? 0);
  const openChat = () => { if (!s.chat) return; keepChat(s.agent, s.chat); router.push(s.agent === "chief" ? "/agent" : `/agent/${s.agent}`); };
  const line = (
    <>
      <span className="w-5 shrink-0 text-end text-body-2-regular text-text-tertiary tabular-nums">{s.n}</span>
      <span className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-0.5">
        <span className="min-w-[60%] flex-1 text-body-medium text-text-primary [overflow-wrap:anywhere]">{title}</span>
        <span className="flex shrink-0 items-center gap-2 text-body-2-regular text-text-tertiary">
          {once && <span title={t("Only the first time")}>{t("once")}</span>}
          {price > 0 && <span className="tabular-nums" title={stepCost(s)}>{usd(price)}</span>}
          <AgentTag agent={s.agent} />
        </span>
      </span>
      <RiArrowRightSLine className={`size-4 shrink-0 text-text-tertiary transition-transform motion-reduce:transition-none ${open ? "rotate-90" : ""} ${more ? "" : "invisible"}`} aria-hidden />
    </>
  );
  return (
    <li className="flex flex-col border-b border-separator-border last:border-b-0">
      {more
        ? <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex min-h-12 w-full cursor-pointer items-center gap-3 py-2.5 text-start">{line}</button>
        : <div className="flex min-h-12 items-center gap-3 py-2.5">{line}</div>}
      <div className="flex flex-col gap-0.5 ps-8 pe-7 [&:not(:empty)]:pb-2">
        {open && <span className="text-body-2-regular whitespace-pre-line text-text-secondary [overflow-wrap:anywhere]">{tx(s.what)}</span>}
        {open && <span className="text-body-2-regular text-text-tertiary">{stepCost(s)}</span>}
        {live && s.state !== "todo" && (
          <span className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-body-2-regular text-text-secondary">
            <StepIcon s={s.state} />{tx(STEP_STATE[s.state])}
            {s.links?.map((l) => <a key={l.href} href={l.href} onClick={(e) => { e.preventDefault(); router.push(l.href); }} className="text-accent-600 hover:underline">{l.label}</a>)}
            {s.chat && <button type="button" onClick={openChat} className="cursor-pointer text-accent-600 hover:underline">{t("Open the {agent} chat", { agent: s.agentName })}</button>}
          </span>
        )}
        {live && s.note && s.state !== "todo" && <span className="line-clamp-2 text-body-2-regular text-text-tertiary">{plainNote(s.note)}</span>}
        {live && s.approve && (s.state === "waiting" || s.approve.auto != null) && <StepAsk a={s.approve} />}
      </div>
    </li>
  );
}

/** "Spend without asking": per plan, off by default. Paid data, pictures, videos and research inside the plan
 *  then run without a card up to the plan's own limit; sends, posts and publishing still ask every time. One amount on
 *  the card, the limit: a second one read as a second limit, and an amount over the limit was quietly cut to it. */
export function AutoSpend({ p, limit }: { p: GoalPlan; /** The limit as typed on a plan not approved yet. */ limit: number }) {
  const [on, setOn] = useState(!!p.autoSpend);
  const [busy, setBusy] = useState(false);
  const save = async (next: boolean, usd?: number) => {
    setBusy(true);
    try { setOn((await runAction("chief.planAutoSpend", { id: p.id, on: next, ...(usd != null ? { usd } : {}) })).on); }
    catch (e) { toast(t("Didn't save"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  // Approving sets it to the limit on the card; a limit raised later leaves it where it was until they say so.
  const upTo = p.state === "draft" ? limit : Math.min(p.autoUsd ?? limit, limit);
  return (
    <div data-auto-spend className={LINE}>
      <span className="flex min-w-[12rem] flex-1 flex-col gap-0.5">
        <span className="text-body-regular text-text-primary">{t("Spend without asking")}</span>
        <span role="status" className="text-body-2-regular text-text-tertiary">
          {on ? t("Paid steps run on their own, up to {usd} a month. Sending and posting always ask.", { usd: whole(upTo) }) : t("Off: every paid step asks first.")}
        </span>
      </span>
      {on && upTo < limit && <Primary compact variant="secondary" label={t("Use the whole {usd}", { usd: whole(limit) })} busy={busy} disabled={busy} onClick={() => void save(true, limit)} />}
      <Toggle label={t("Spend without asking")} on={on} disabled={busy} onChange={(v) => void save(v, v ? limit : undefined)} />
    </div>
  );
}

/** How often a plan in the making runs, and another rhythm in one tap. It goes to the Chief as words, so the steps are
 *  fitted to it too (three posts on Monday is one post a day). */
function Runs({ p, open: can }: { p: GoalPlan; open: boolean }) {
  const [open, setOpen] = useState(false);
  const say = (text: string) => { setOpen(false); window.dispatchEvent(new CustomEvent("agent-frame:answer", { detail: text })); };
  return (
    <div className={LINE}>
      <span className="min-w-[6rem] flex-1 text-body-regular text-text-secondary">{t("Runs")}</span>
      <span className="flex flex-wrap items-center gap-x-3 gap-y-1 text-body-regular text-text-primary">
        <span>{p.when ? whenShown(p.when) : t("Once")}{p.when && !can ? ` · ${t("Work › Schedules")}` : ""}</span>
        {can && <button type="button" aria-expanded={open} aria-label={t("Change how often it runs")} onClick={() => setOpen(!open)} className="cursor-pointer rounded text-accent-600 hover:underline">{open ? t("Close") : t("Change")}</button>}
      </span>
      {open && (
        <span role="group" aria-label={t("How often it runs")} className="flex basis-full flex-wrap items-center gap-2">
          <Primary compact variant="secondary" label={t("Every day")} onClick={() => say(t("Run this plan every day instead, and fit the steps to that."))} />
          <Primary compact variant="secondary" label={t("Every weekday")} onClick={() => say(t("Run this plan every weekday instead, and fit the steps to that."))} />
          <Primary compact variant="secondary" label={t("Once a week")} onClick={() => say(t("Run this plan once a week instead, and fit the steps to that."))} />
          <span className="text-body-2-regular text-text-tertiary">{t("Or tell me the days and times.")}</span>
        </span>
      )}
    </div>
  );
}

/** The monthly limit stopped the plan: the higher one, theirs to change, and the yes to it. */
function RaiseLimit({ p, to }: { p: GoalPlan; to: number }) {
  const [amount, setAmount] = useState(String(to));
  const [busy, setBusy] = useState(false);
  const typed = Number(amount);
  const valid = Number.isFinite(typed) && typed > p.limitUsd;
  const raise = async () => {
    setBusy(true);
    try { const r = await runAction("chief.raisePlanLimit", { id: p.id, from: p.limitUsd, to: typed }); toast(tx(r.say), { status: "success" }); }
    catch (e) { toast(t("Didn't save"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  return (
    <div className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-primary" data-raise-limit>
      <span>{t("Raise the limit from {from} to", { from: usd(p.limitUsd) })}</span>
      <LimitInput value={amount} onChange={setAmount} disabled={busy} />
      <span>{t("a month")}</span>
      <Primary compact label={p.state === "running" && p.steps.some((s) => s.approve?.state === "asked") ? t("Raise the limit") : t("Raise and carry on")} busy={busy} disabled={busy || !valid} onClick={() => void raise()} />
    </div>
  );
}

function LimitInput({ value, onChange, disabled }: { value: string; onChange: (v: string) => void; disabled?: boolean }) {
  return (
    <span className="relative inline-flex items-center">
      <span aria-hidden className="pointer-events-none absolute start-2.5 text-text-tertiary">$</span>
      <input type="number" min={0} step="1" inputMode="decimal" value={value} aria-label={t("Dollars a month")} disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
        className="h-9 w-24 rounded-lg border border-separator-border bg-background-primary-default ps-6 pe-2 tabular-nums text-text-primary" />
    </span>
  );
}

/** The plan card. An older version of a changed plan folds to one line (the newest card is below it). */
export function PlanCard({ p }: { p: GoalPlan }) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState("");
  const [every, setEvery] = useKept(`${p.id}:every`, false);
  // The limit as typed, for the version it was typed on (a changed plan shows its own again).
  const [typed, setTyped] = useKept<{ version: number; value: string } | null>(`${p.id}:limit`, null);
  const limit = typed?.version === p.version ? typed.value : String(p.limitUsd);
  const setLimit = (value: string) => setTyped({ version: p.version, value });
  const limitOk = limit.trim() !== "" && Number.isFinite(Number(limit)) && Number(limit) >= 0;
  // Folded whatever the plan's state: once it ran, the older card showed the live plan too, two full cards.
  const old = p.shownVersion != null && p.shownVersion < p.version;
  if (old) return <p className="ps-1 text-body-2-regular text-text-tertiary">{t("Plan changed: the newest version is below.")}</p>;
  const live = p.state !== "draft";
  const approve = async () => {
    setBusy(true);
    try { const r = await runAction("chief.startPlan", { id: p.id, version: p.version, limitUsd: Number(limit) }); setSaid(r.say ?? t("Started")); }
    catch (e) { toast(t("Didn't start"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  // A finished one-time plan is a playbook: every step runs once more.
  const again = async () => {
    setBusy(true);
    try { const r = await runAction("chief.startPlan", { id: p.id, version: p.version }); toast(tx(r.say ?? "") || t("Started"), { status: "success" }); }
    catch (e) { toast(t("Didn't start"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  const done = p.steps.filter((s) => s.state === "done").length;
  const fold = p.steps.length > SHOW_STEPS + 2 && !every;
  const shown = fold ? p.steps.filter((s, i) => i < SHOW_STEPS || ["running", "waiting", "failed"].includes(s.state)) : p.steps;
  const parts = planParts(p);
  const list = (steps: GoalPlanStep[]) => <ol className="flex flex-col rounded-xl bg-background-secondary-default px-4">{steps.map((s) => <StepRow key={s.n} plan={p.id} s={s} live={live} once={!parts && !!p.when && !s.repeats} />)}</ol>;
  const part = (head: string, steps: GoalPlanStep[]) => steps.length > 0 && <div className="flex flex-col gap-2"><h4 className="ps-1 text-body-2-medium text-text-secondary">{head}</h4>{list(steps)}</div>;
  return (
    <Card title={tx(p.title)} meta={planState(p)} from="chief" label={t("Plan: {title}", { title: p.title })}>
      <div className="flex flex-col gap-5 pt-1 pb-1">
        {p.measure && <PlanGoalBox id={p.id} g={p.measure} live={live} />}
        {parts ? <>{part(t("First, once"), shown.filter((s) => !s.repeats))}{part(t("Then each time: {when}", { when: whenShown(p.when!) }), shown.filter((s) => s.repeats))}</> : list(shown)}
        {(fold || every) && p.steps.length > SHOW_STEPS + 2 && <button type="button" aria-expanded={every} onClick={() => setEvery(!every)} className="w-fit cursor-pointer ps-1 text-body-2-regular text-accent-600 hover:underline">{every ? t("Show fewer steps") : t("Show all {n} steps", { n: String(p.steps.length) })}</button>}
        <div className="flex flex-col rounded-xl bg-background-secondary-default px-4">
          <Runs p={p} open={p.state === "draft" && !said} />
          <div className={LINE}>
            <span className="min-w-[6rem] flex-1 text-body-regular text-text-secondary">{t("Cost")}</span>
            <span className="text-body-regular text-text-primary tabular-nums">{p.firstUsd <= 0 ? t("Free: your own AI writes it")
              : !p.when ? usd(p.firstUsd)
              : usd(p.firstUsd) === usd(p.againUsd) ? t("{again} a run · about {month} a month", { again: usd(p.againUsd), month: usd(p.monthUsd) })
              : t("{first} the first run, then {again} a run · about {month} a month", { first: usd(p.firstUsd), again: usd(p.againUsd), month: usd(p.monthUsd) })}</span>
          </div>
          {(p.state === "draft" && !said || p.limitUsd > 0 || p.spentUsd > 0) && (
            <div className={LINE}>
              <span className="min-w-[6rem] flex-1 text-body-regular text-text-secondary">{t("Most it can spend")}</span>
              {p.state === "draft" && !said
                ? <span className="flex items-center gap-2 text-body-regular text-text-primary"><LimitInput value={limit} onChange={setLimit} disabled={busy} />{t("a month")}</span>
                : <span className="text-body-regular text-text-primary tabular-nums">{t("{limit} a month", { limit: usd(p.limitUsd) })}{live ? ` · ${t("{spent} spent", { spent: usd(p.spentUsd) })}` : ""}</span>}
            </div>
          )}
          {p.state !== "done" && p.state !== "cancelled" && <AutoSpend key={`${p.id}:${p.autoSpend}`} p={p} limit={p.state === "draft" && limitOk ? Number(limit) : p.limitUsd} />}
        </div>
        {p.pausedWhy && <Warn>{tx(p.pausedWhy)}</Warn>}
        {p.raiseTo != null && <RaiseLimit key={`${p.id}:${p.raiseTo}`} p={p} to={p.raiseTo} />}
        {p.skip && <SkipCard s={p.skip} />}
        {p.state === "draft" && !said ? (
          <div className="flex flex-wrap items-center gap-2">
            <span className="inline-flex" {...keepPress(`plan:${p.id}:${p.version}`)}><Primary compact label={t("Approve the plan")} busy={busy} disabled={busy || !limitOk} onClick={() => void approve()} /></span>
            <span className="text-body-2-regular text-text-tertiary">{t("Or tell me what to change.")}</span>
          </div>
        ) : p.state === "done" && !said ? (
          <div className="flex flex-wrap items-center gap-2">
            <Primary compact variant="secondary" label={t("Run it again")} busy={busy} disabled={busy} onClick={() => void again()} />
            <span className="text-body-2-regular text-text-tertiary">{t("Every step, once more. Paid or sending steps still ask first.")}</span>
          </div>
        ) : said && done === 0 && p.state !== "paused" ? <p role="status" className="flex items-center gap-1.5 text-body-2-regular text-text-secondary"><RiCheckLine className="size-4" aria-hidden />{tx(said)}</p> : null}
      </div>
    </Card>
  );
}

/** What the Chief needs to know before a plan: one question at a time, each answered by a tap or in their own words,
 *  moving on by itself. The numbers go back and forth; the answers go together once the last one is in. */
export function ChoicesCard({ q, open }: { q: PlanQuestion; open: boolean }) {
  const all = q.all?.length ? q.all : [{ q: q.q, choices: q.choices }];
  const id = `ask:${all.map((x) => x.q).join("|")}`;
  const [answers, setAnswers] = useKept<Record<number, string>>(id, {});
  const [seen, setSeen] = useKept(`${id}:at`, 0);
  const [sent, setSent] = useKept(`${id}:sent`, false);
  const [typed, setTyped] = useKept<Record<number, string>>(`${id}:typed`, {});
  if (!open || sent) return null;
  const at = Math.min(seen, all.length - 1), x = all[at]!, many = all.length > 1;
  const own = typed[at] ?? (answers[at] && !x.choices.includes(answers[at]) ? answers[at] : "");
  const say = (text: string) => { setSent(true); window.dispatchEvent(new CustomEvent("agent-frame:answer", { detail: text })); };
  const send = (a: Record<number, string>) => say(!many ? a[0] ?? "" : all.map((y, i) => `${i + 1}. ${y.q}\n${a[i] || t("You decide.")}`).join("\n\n"));
  /** Keep this answer ("" leaves it to the Chief) and go on: the next one, else one passed over, else send. */
  const answer = (v: string) => {
    const a = { ...answers, [at]: v };
    setAnswers(a); setTyped({ ...typed, [at]: x.choices.includes(v) ? "" : v });
    const left = all.map((_, i) => i).filter((i) => a[i] === undefined);
    if (!left.length) send(a); else setSeen(left.find((i) => i > at) ?? left[0]!);
  };
  return (
    <div role="group" aria-label={t("Questions for you")} data-questions="" className="flex w-full max-w-[520px] flex-col gap-3 rounded-[20px] bg-background-primary-default p-4">
      {many && (
        <div className="flex items-center gap-1.5">
          {all.map((y, i) => (
            <button key={i} type="button" aria-label={t("Question {n}: {question}", { n: String(i + 1), question: y.q })} aria-current={i === at ? "step" : undefined} onClick={() => setSeen(i)}
              className={`flex size-7 cursor-pointer items-center justify-center rounded-full text-[13px] font-medium tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:size-11 ${i === at ? "bg-text-primary text-background-primary-default" : "bg-background-secondary-default text-text-secondary hover:bg-background-secondary-hover"}`}>
              {answers[i] && i !== at ? <RiCheckLine className="size-4" aria-hidden /> : i + 1}
            </button>
          ))}
        </div>
      )}
      <p aria-live="polite" className="text-[15px] leading-6 font-medium text-text-primary">{x.q}</p>
      {x.choices.length > 0 && <div className="flex flex-col gap-1.5">{x.choices.map((c) => (
        <button key={c} type="button" aria-pressed={answers[at] === c} onClick={() => answer(c)}
          className={`min-h-10 w-full cursor-pointer rounded-xl px-3 py-2 text-start text-[14px] leading-5 ring-1 outline-none ring-inset focus-visible:ring-2 focus-visible:ring-border-focus-ring max-lg:min-h-11 ${answers[at] === c ? "bg-background-secondary-default text-text-primary ring-text-primary" : "text-text-primary ring-border-button-default hover:bg-background-secondary-hover"}`}>{c}</button>
      ))}</div>}
      <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); if (own.trim()) answer(own.trim()); }}>
        <input key={at} value={own} onChange={(e) => setTyped({ ...typed, [at]: e.target.value })} aria-label={t("Your answer to: {question}", { question: x.q })} placeholder={x.choices.length ? t("Or in your own words") : t("Your answer")}
          className="h-10 min-w-0 flex-1 rounded-xl bg-background-secondary-default px-3 text-[14px] text-text-primary outline-none placeholder:text-text-tertiary focus-visible:ring-2 focus-visible:ring-border-focus-ring focus-visible:ring-inset" />
        {own.trim() && <Primary compact label={many && all.some((_, i) => i !== at && answers[i] === undefined) ? t("Next") : t("Send")} onClick={() => answer(own.trim())} />}
      </form>
      <div className="flex flex-wrap items-center gap-2">
        {many && <Primary compact variant="ghost" label={t("Skip this one")} onClick={() => answer("")} />}
        <Primary compact variant="ghost" label={t("Just go")} onClick={() => { const got = all.some((_, i) => answers[i]); const go = t("Just go: use your best guess for the rest."); if (got) say(`${all.map((y, i) => answers[i] ? `${i + 1}. ${y.q}\n${answers[i]}` : "").filter(Boolean).join("\n\n")}\n\n${go}`); else say(go); }} />
      </div>
    </div>
  );
}

const SKIP_CHOSEN: Record<NonNullable<PlanSkip["choice"]>, string> = {
  finish: msg("You chose: finish the last run first"), anyway: msg("You chose: run the new one now"), skip: msg("You chose: skip this one"),
};

/** A repeating plan's run that didn't start because the last run isn't finished: what happened and what
 *  to do. Nothing runs until the person picks one; once answered (here, on the plan card or in another window) it
 *  shows the choice. */
export function SkipCard({ s }: { s: PlanSkip }) {
  const [busy, setBusy] = useState<"" | "finish" | "anyway" | "skip">("");
  const [chose, setChose] = useState<PlanSkip["choice"]>();
  const chosen = s.choice ?? chose;
  // What happened is a toast: this card goes away with the plan's next refresh, and the line went with it at once.
  const pick = async (choice: "finish" | "anyway" | "skip") => {
    setBusy(choice);
    try { const r = await runAction("chief.skipChoice", { plan: s.plan, occurrence: s.occurrence, choice }); setChose(choice); toast(tx(r.say ?? "") || t("Done"), { status: "success" }); }
    catch (e) { toast(t("Didn't go through"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy("");
  };
  const head = t("Run {round} isn't finished ({why}), so the next run didn't start.", { round: String(s.round), why: s.why });
  return (
    <div role="group" aria-label={t("Skipped run: {title}", { title: s.title })} className="flex flex-col gap-2 rounded-xl border border-separator-border px-3 py-2">
      <span className="text-body-2-regular text-text-secondary">{head}</span>
      {chosen ? <span role="status" className="text-body-2-regular text-text-tertiary">{tx(SKIP_CHOSEN[chosen])}</span>
        : s.open ? (
          <span className="flex flex-wrap items-center gap-2">
            <span title={t("Try the stopped step again, or approve the one waiting. The next run stays on its schedule.")}><Primary compact label={t("Finish the last run first")} busy={busy === "finish"} disabled={!!busy} onClick={() => void pick("finish")} /></span>
            <span title={t("Start the new run now. The last run's open steps stop.")}><Primary compact variant="secondary" label={t("Run the new one now anyway")} busy={busy === "anyway"} disabled={!!busy} onClick={() => void pick("anyway")} /></span>
            <span title={t("Nothing runs now. The next run stays on its schedule.")}><Primary compact variant="ghost" label={t("Skip this one")} busy={busy === "skip"} disabled={!!busy} onClick={() => void pick("skip")} /></span>
          </span>
        ) : <span className="text-body-2-regular text-text-tertiary">{t("The plan has moved on: nothing to choose.")}</span>}
    </div>
  );
}
