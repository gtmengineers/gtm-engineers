"use client";
// What a playbook is for, on its card: the one number it should bring, where that is counted, how it stands since the
// playbook started; and the one question when the app can't tell (which number, or where it's counted). Nothing is asked
// when the place is already known.
import { useRouter } from "next/navigation";
import { useState } from "react";
import { toast } from "@/components/agent-ui/base/toast/toast";
import type { PlanGoal } from "@/contracts/frame";
import { runAction } from "@/lib/data/hooks";
import { msg, t, tx } from "@/lib/i18n";
import { useConnect } from "./live-jobs";
import { Primary, Warn } from "./ui";

const KINDS: { key: string; name: string }[] = [
  { key: "demos", name: msg("Demos booked") }, { key: "signups", name: msg("Sign-ups") }, { key: "deals", name: msg("New deals") },
  { key: "leads", name: msg("Leads") }, { key: "subscribers", name: msg("New subscribers") }, { key: "replies", name: msg("Replies") },
  { key: "visits", name: msg("Website visits") }, { key: "clicks", name: msg("Clicks from Google") },
  { key: "responses", name: msg("Likes and comments") }, { key: "views", name: msg("Post views") },
];
/** The server's answers and places (areas b/measure.rs), here so they are translated. */
export const PLACES = [msg("Connect Calendly"), msg("Connect Cal.com"), msg("Connect HubSpot"), msg("Connect Google Analytics"), msg("Connect Search Console"), msg("Connect Instagram"),
  msg("It's a conversion in Google Analytics"), msg("Count likes and comments instead"), msg("Add the account you post from"), msg("I'll tell you the number"), msg("Your posts"), msg("Your inbox here")];
const num = (n: number) => n.toLocaleString(undefined, { maximumFractionDigits: 1 });
const field = "rounded-lg border border-separator-border bg-background-primary-default px-2 py-1 text-body-2-regular text-text-primary";

export function PlanGoalBox({ id, g, live }: { id: string; g: PlanGoal; live: boolean }) {
  const [busy, setBusy] = useState("");
  const [edit, setEdit] = useState(false);
  const router = useRouter();
  const { go: connect, say: connectSay, busy: connecting } = useConnect();
  const name = g.name ? tx(g.name) : "";
  const set = async (key: string, v: { kind?: string; name?: string; target?: number; source?: string }) => {
    setBusy(key);
    try { await runAction("chief.planGoalSet", { id, ...v }); if (key === "target" || v.source) setEdit(false); }
    catch (e) { toast(t("Didn't save"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy("");
  };
  const ask = g.ask;
  const question = !ask ? "" : ask.why === "goal" ? t("What should this bring you?")
    : ask.why === "which" ? t("I take it the goal here is “{goal}”. Which of these counts it?", { goal: name })
    : ask.why === "out" ? t("{tool} isn't signed in, so I can't count this yet.", { tool: ask.tool ?? "" })
    : t("I take it the goal here is “{goal}”, but I can't find where that's counted. Where do you see that number today?", { goal: name });
  const places = (
    <div className="flex flex-wrap items-center gap-2" role="group" aria-label={t("Where it's counted")}>
      {(g.choices ?? []).filter((c) => !c.source || c.source !== g.source).map((c) => (
        <Primary key={c.name} compact variant="secondary" label={tx(c.name)} busy={busy === c.name} disabled={!!busy || connecting}
          onClick={() => void (c.open ? router.push(c.open) : c.connect ? connect(c.connect) : set(c.name, c.kind ? { kind: c.kind } : { source: c.source }))} />
      ))}
      {(g.choices ?? []).some((c) => c.connect === "calendly" || c.connect === "cal-com") && <span className="basis-full text-body-2-regular text-text-tertiary">{t("A calendar: I read your bookings every hour and count each one once. Cancelled ones don't count.")}</span>}
      {connectSay && <span role="status" className="basis-full text-body-2-regular text-text-secondary">{connectSay}</span>}
    </div>
  );
  return (
    <section aria-label={t("Goal")} data-plan-goal className="flex flex-col gap-3 rounded-xl border border-separator-border px-4 py-3">
      {g.name && (
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-body-2-regular">
          <span className="text-text-tertiary">{t("Goal")}</span>
          <span className="text-body-2-medium text-text-primary">{name}</span>
          {g.sourceName && <span className="text-text-tertiary">{g.told ? t("you give the number") : t("counted in {place}", { place: tx(g.sourceName) })}</span>}
          <button type="button" aria-expanded={edit} onClick={() => setEdit(!edit)} className="ms-auto cursor-pointer rounded text-accent-600 hover:underline">{edit ? t("Close") : t("Change")}</button>
        </div>
      )}
      {!edit && g.name && !ask && <Standing g={g} live={live} />}
      {!edit && live && g.told && <Give key={g.now ?? "none"} id={id} name={name} due={!!g.due} now={g.now ?? null} />}
      {g.trouble && <Warn>{g.trouble}</Warn>}
      {ask && !edit && <p className="text-body-2-regular text-text-primary">{question}</p>}
      {ask && !edit && ask.why !== "goal" && places}
      {(edit || ask?.why === "goal") && <Pick g={g} busy={busy} set={set} />}
      {edit && (g.choices?.length ?? 0) > 0 && <div className="flex flex-col gap-1"><span className="text-body-2-regular text-text-tertiary">{t("Count it somewhere else")}</span>{places}</div>}
    </section>
  );
}

/** The number: since it started against the same time before, or the last 30 days on a draft. */
function Standing({ g, live }: { g: PlanGoal; live: boolean }) {
  if (!live) return g.lately == null && !g.target ? null : (
    <p className="text-body-2-regular text-text-secondary tabular-nums">
      {[g.lately != null ? t("{n} in the last 30 days", { n: num(g.lately) }) : "", g.target ? t("target {n}", { n: num(g.target) }) : ""].filter(Boolean).join(" · ")}
    </p>
  );
  if (g.now == null) return g.told ? null : <p className="text-body-2-regular text-text-secondary">{t("No number yet. It shows here after the first read.")}</p>;
  return (
    <p className="flex flex-wrap items-baseline gap-x-2 tabular-nums" data-goal-now>
      <span className="text-title-3-semi-bold text-[22px] leading-7 font-semibold text-text-primary">{num(g.now)}</span>
      <span className="text-body-2-regular text-text-secondary">
        {[t("since it started"), g.target ? t("target {n}", { n: num(g.target) }) : "", g.before != null ? t("{n} in the same time before", { n: num(g.before) }) : ""].filter(Boolean).join(" · ")}
      </span>
    </p>
  );
}

/** Nothing connected counts it: they type the total so far, asked once a week. */
function Give({ id, name, due, now }: { id: string; name: string; due: boolean; now: number | null }) {
  const [v, setV] = useState(now == null ? "" : String(now));
  const [busy, setBusy] = useState(false);
  const ok = v.trim() !== "" && Number.isFinite(Number(v)) && Number(v) >= 0 && (due || Number(v) !== now);
  const save = async () => {
    if (!ok || busy) return;
    setBusy(true);
    try { await runAction("chief.goalNumber", { id, total: Number(v) }); toast(t("Saved"), { status: "success" }); }
    catch (e) { toast(t("Didn't save"), { description: e instanceof Error ? e.message : String(e), status: "error" }); }
    setBusy(false);
  };
  return (
    <form className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary" onSubmit={(e) => { e.preventDefault(); void save(); }}>
      <label className="flex items-center gap-2">{due ? t("{goal}: how many in total by now?", { goal: name }) : t("Total so far")}
        <input type="number" min={0} step="any" inputMode="decimal" value={v} onChange={(e) => setV(e.target.value)} disabled={busy} className={`${field} w-20 tabular-nums`} />
      </label>
      <Primary compact variant="secondary" label={t("Save")} busy={busy} disabled={busy || !ok} onClick={() => void save()} />
    </form>
  );
}

/** Another goal, their own words for one, and a target. */
function Pick({ g, busy, set }: { g: PlanGoal; busy: string; set: (key: string, v: { kind?: string; name?: string; target?: number }) => Promise<void> }) {
  const [own, setOwn] = useState("");
  const [target, setTarget] = useState(g.target != null ? String(g.target) : "");
  const list = g.ask?.kinds ?? KINDS;
  const okTarget = target.trim() === "" ? g.target != null : Number.isFinite(Number(target)) && Number(target) >= 0 && Number(target) !== g.target;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2" role="group" aria-label={t("What it should bring")}>
        {list.filter((k) => k.key !== g.kind).map((k) => <Primary key={k.key} compact variant="secondary" label={tx(k.name)} busy={busy === k.key} disabled={!!busy} onClick={() => void set(k.key, { kind: k.key })} />)}
      </div>
      <form className="flex flex-wrap items-center gap-2" onSubmit={(e) => { e.preventDefault(); if (own.trim()) void set("own", { kind: "other", name: own.trim() }); }}>
        <input value={own} maxLength={60} onChange={(e) => setOwn(e.target.value)} placeholder={t("Or in your words")} aria-label={t("Goal in your words")} className={`${field} w-48`} />
        <Primary compact variant="ghost" label={t("Use this")} busy={busy === "own"} disabled={!!busy || !own.trim()} onClick={() => void set("own", { kind: "other", name: own.trim() })} />
      </form>
      {g.name && (
        <form className="flex flex-wrap items-center gap-2 text-body-2-regular text-text-secondary" onSubmit={(e) => { e.preventDefault(); if (okTarget) void set("target", { target: Number(target || 0) }); }}>
          <label className="flex items-center gap-2">{t("Target")}<input type="number" min={0} step="any" inputMode="decimal" value={target} onChange={(e) => setTarget(e.target.value)} className={`${field} w-24 tabular-nums`} /></label>
          <Primary compact variant="ghost" label={t("Set the target")} busy={busy === "target"} disabled={!!busy || !okTarget} onClick={() => void set("target", { target: Number(target || 0) })} />
        </form>
      )}
    </div>
  );
}
