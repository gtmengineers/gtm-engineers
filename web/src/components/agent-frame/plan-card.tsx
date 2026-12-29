"use client";
// The Chief runs a goal: the one plan card in the Chief's chat (steps in order, who does each, the repeat,
// every cost and the total, the monthly limit, Approve the plan), live as the steps run (each step's state and what it
// made); and the tap-to-answer question that comes before it (choices + Just go).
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

/** Past this many steps the rest fold; steps that are working, waiting or stopped always show. */
const SHOW_STEPS = 12;

/** One step on one line: what it makes first, then who does it and its price. The full instructions open under it. */
function StepRow({ s, live, once }: { s: GoalPlanStep; live: boolean; once: boolean }) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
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
        ? <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex min-h-10 w-full cursor-pointer items-center gap-3 py-2 text-start">{line}</button>
        : <div className="flex min-h-10 items-center gap-3 py-2">{line}</div>}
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

/** "Spend up to $X a month without asking": per plan, off by default, $X starts as the monthly limit. Paid
 *  data, pictures, videos and research inside the plan then run without a card while they fit; sends, posts and
 *  publishing still ask every time. */
export function AutoSpend({ p }: { p: GoalPlan }) {
  const [on, setOn] = useState(!!p.autoSpend);
  const [amount, setAmount] = useState(String(p.autoUsd ?? p.limitUsd));
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState("");
  const save = async (next: boolean, usd?: number) => {
    setBusy(true);
    try {
      const r = await runAction("chief.planAutoSpend", { id: p.id, on: next, ...(usd != null ? { usd } : {}) });
      setOn(r.on); setAmount(String(r.autoUsd)); setSaid(r.say);
    } catch (e) { toast(t("Didn't save"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  const typed = Number(amount);
  const valid = amount.trim() !== "" && Number.isFinite(typed) && typed >= 0;
  const changed = valid && Math.abs(typed - (p.autoUsd ?? p.limitUsd)) > 1e-9;
  return (
    <div className="flex flex-col gap-1" data-auto-spend>
      <label className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-primary">
        <Toggle label={t("Spend without asking")} on={on} disabled={busy} onChange={(v) => void save(v, valid ? typed : undefined)} />
        <span>{t("Spend up to")}</span>
        <input type="number" min={0} step="1" inputMode="decimal" value={amount} aria-label={t("Dollars a month")} disabled={busy}
          onChange={(e) => setAmount(e.target.value)}
          className="w-20 rounded-lg border border-separator-border bg-background-primary-default px-2 py-0.5 tabular-nums text-text-primary" />
        <span>{t("a month without asking")}</span>
        {on && changed && <Primary compact variant="secondary" label={t("Save amount")} busy={busy} disabled={busy} onClick={() => void save(true, typed)} />}
      </label>
      <span className="text-body-2-regular text-text-tertiary" title={t("Sending, posting and publishing still ask every time. Past the amount, it asks again.")}>
        {on ? t("Paid data, pictures, videos and research run without asking; each one shows in Activity.") : t("Off: every paid step asks first.")}
      </span>
      <span role="status" className="text-body-2-regular text-text-secondary">{said ? tx(said) : ""}</span>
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
      <span className="flex items-center gap-1">$<LimitInput value={amount} onChange={setAmount} disabled={busy} /></span>
      <span>{t("a month")}</span>
      <Primary compact label={p.state === "running" && p.steps.some((s) => s.approve?.state === "asked") ? t("Raise the limit") : t("Raise and carry on")} busy={busy} disabled={busy || !valid} onClick={() => void raise()} />
    </div>
  );
}

function LimitInput({ value, onChange, disabled }: { value: string; onChange: (v: string) => void; disabled?: boolean }) {
  return (
    <input type="number" min={0} step="1" inputMode="decimal" value={value} aria-label={t("Dollars a month")} disabled={disabled}
      onChange={(e) => onChange(e.target.value)}
      className="w-20 rounded-lg border border-separator-border bg-background-primary-default px-2 py-0.5 tabular-nums text-text-primary" />
  );
}

/** The plan card. An older version of a changed plan folds to one line (the newest card is below it). */
export function PlanCard({ p }: { p: GoalPlan }) {
  const [busy, setBusy] = useState(false);
  const [said, setSaid] = useState("");
  const [every, setEvery] = useState(false);
  // The limit as typed, for the version it was typed on (a changed plan shows its own again).
  const [typed, setTyped] = useState<{ version: number; value: string } | null>(null);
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
  const list = (steps: GoalPlanStep[]) => <ol className="flex flex-col rounded-xl bg-background-secondary-default px-3">{steps.map((s) => <StepRow key={s.n} s={s} live={live} once={!parts && !!p.when && !s.repeats} />)}</ol>;
  const part = (head: string, steps: GoalPlanStep[]) => steps.length > 0 && <div className="flex flex-col gap-1"><h4 className="ps-1 text-body-2-medium text-text-secondary">{head}</h4>{list(steps)}</div>;
  return (
    <Card title={tx(p.title)} meta={planState(p)} from="chief" label={t("Plan: {title}", { title: p.title })}>
      <div className="flex flex-col gap-2">
        {p.measure && <PlanGoalBox id={p.id} g={p.measure} live={live} />}
        {parts ? <>{part(t("First, once"), shown.filter((s) => !s.repeats))}{part(t("Then each time: {when}", { when: whenShown(p.when!) }), shown.filter((s) => s.repeats))}</> : list(shown)}
        {(fold || every) && p.steps.length > SHOW_STEPS + 2 && <button type="button" aria-expanded={every} onClick={() => setEvery(!every)} className="w-fit cursor-pointer ps-1 text-body-2-regular text-accent-600 hover:underline">{every ? t("Show fewer steps") : t("Show all {n} steps", { n: String(p.steps.length) })}</button>}
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-body-2-regular">
          <dt className="text-text-tertiary">{t("Runs")}</dt><dd className="text-text-primary">{p.when ? whenShown(p.when) : t("Once")}{p.when && live ? ` · ${t("Work › Schedules")}` : ""}</dd>
          <dt className="text-text-tertiary">{t("Cost")}</dt>
          <dd className="text-text-primary tabular-nums">{p.firstUsd > 0 ? (p.when ? t("{first} the first run, then {again} a run · about {month} a month", { first: usd(p.firstUsd), again: usd(p.againUsd), month: usd(p.monthUsd) }) : usd(p.firstUsd)) : t("Free: your own AI writes it")}</dd>
          {p.state === "draft" && !said
            ? <><dt className="text-text-tertiary">{t("Limit")}</dt><dd className="flex flex-wrap items-center gap-2 text-text-primary"><span>$</span><LimitInput value={limit} onChange={setLimit} disabled={busy} /><span>{t("a month")}</span></dd></>
            : (p.limitUsd > 0 || p.spentUsd > 0) && <><dt className="text-text-tertiary">{t("Limit")}</dt><dd className="text-text-primary tabular-nums">{t("{limit} a month", { limit: usd(p.limitUsd) })}{live ? ` · ${t("{spent} spent", { spent: usd(p.spentUsd) })}` : ""}</dd></>}
        </dl>
        {p.state !== "done" && p.state !== "cancelled" && <AutoSpend key={`${p.id}:${p.autoSpend}:${p.autoUsd}`} p={p} />}
        {p.pausedWhy && <Warn>{tx(p.pausedWhy)}</Warn>}
        {p.raiseTo != null && <RaiseLimit key={`${p.id}:${p.raiseTo}`} p={p} to={p.raiseTo} />}
        {p.skip && <SkipCard s={p.skip} />}
        {p.state === "draft" && !said ? (
          <div className="flex flex-wrap items-center gap-2">
            <Primary compact label={t("Approve the plan")} busy={busy} disabled={busy || !limitOk} onClick={() => void approve()} />
            <span className="text-body-2-regular text-text-tertiary">{t("Or tell me what to change. Paid or sending steps still ask first.")}</span>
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

/** The Chief's question before a plan: one tap answers it; Just go skips the rest. Only the newest one can be tapped. */
export function ChoicesCard({ q, open }: { q: PlanQuestion; open: boolean }) {
  const [picked, setPicked] = useState("");
  if (!open && !picked) return null;
  const say = (text: string) => { setPicked(text); window.dispatchEvent(new CustomEvent("agent-frame:answer", { detail: text })); };
  return (
    <div role="group" aria-label={q.q} className="flex flex-wrap items-center gap-2 ps-1">
      {q.of > 1 && <span className="text-body-2-regular text-text-tertiary tabular-nums">{t("{n} of {of}", { n: String(q.n), of: String(q.of) })}</span>}
      {picked ? <span className="text-body-2-regular text-text-secondary">{tx(picked)}</span> : (
        <>
          {q.choices.map((c) => <Primary key={c} compact variant="secondary" label={tx(c)} onClick={() => say(c)} />)}
          <Primary compact variant="ghost" label={t("Just go")} onClick={() => say(t("Just go: use your best guess for the rest."))} />
        </>
      )}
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
