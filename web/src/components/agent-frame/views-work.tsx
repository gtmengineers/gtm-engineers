"use client";
import { t, tn, tx, msg } from "@/lib/i18n";
// Chief of staff's Work (all agents), Board and Activity artifacts (flows.md F2, F6, F8). Variants come from the
// artifact id ("work:empty", "board:huge") so every state has its own address.
import { decideWork, useActivity, useBoard, useWork } from "./frame-api";
import { usePathname, useRouter } from "next/navigation";
import { jumpToMessage } from "./jump";
import { openChat } from "./past-chats";
import { useAgentView } from "@/components/agent-ui/kit/patterns/pins";
import { liveCompany } from "./frame-api";
import { runAction, useView } from "@/lib/data/hooks";
import { toast } from "@/components/agent-ui/base/toast/toast";
import { ScheduleEditor, scheduleFrom } from "@/components/agent-ui/kit";
import { RiArrowRightSLine, RiSearchLine } from "@remixicon/react";
import { useMemo, useState } from "react";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { RunningDot, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { walletOn } from "@/lib/mode";
import { shownPrice } from "@/lib/job-price";
import { planState, whenShown } from "./plan-words";
import { needsOrder } from "./cards";
import type { BoardCard, Run, Schedule, WorkGroup, WorkRow } from "@/contracts/frame";
import { AGENTS, type AgentKey } from "./registry";
import { BUDGET_STOP, BudgetStop } from "./budget-stop";
import { AgentTag, Card, Done, Empty, Group, Line, Primary, Row, Skeleton, Toggle, Warn } from "./ui";
import { PanelTitle } from "@/app/agent/linkedin/_shared/panels";
import { SleptLine } from "./always-on";
import { PlanCard } from "./plan-card";

const GROUPS: [WorkGroup, string][] = [["needs", msg("Waiting for your OK")], ["running", msg("Running")], ["waiting", msg("Waiting on someone")], ["scheduled", msg("Scheduled")], ["done", msg("Done this week")]];

function Search({ q, setQ, label }: { q: string; setQ: (v: string) => void; label: string }) {
  return (
    <label className="mx-1 flex h-11 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10">
      <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
      <input aria-label={tx(label)} placeholder={tx(label)} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
    </label>
  );
}

function AgentFilter({ value, onChange }: { value: AgentKey | "all"; onChange: (v: AgentKey | "all") => void }) {
  const workRows = useWork().rows; const allWork = () => workRows;
  return (
    <div className="flex min-w-0 gap-1 overflow-x-auto px-1 [scrollbar-width:none]" role="radiogroup" aria-label={t("Agent")}>
      <button type="button" role="radio" aria-checked={value === "all"} onClick={() => onChange("all")} className={cx("flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium max-lg:h-11", value === "all" ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{t("All agents")}</button>
      {AGENTS.filter((a) => allWork().some((w) => w.agent === a.key)).map((a) => (
        <button key={a.key} type="button" role="radio" aria-checked={value === a.key} aria-label={tx(a.name)} title={tx(a.name)} onClick={() => onChange(a.key)}
          className={cx("flex h-9 shrink-0 cursor-pointer items-center gap-1.5 rounded-full px-2 max-lg:h-11", value === a.key ? "bg-background-secondary-hover" : "hover:bg-background-secondary-hover")}>
          <AgentTag agent={a.key} name={value === a.key} />
        </button>
      ))}
    </div>
  );
}

/** `lead`: the group's first item carries the one blue button; the rest are outlined (one primary per place). */
/** After a backup was restored: what may have gone out since it was made, each with its own answer. */
function HeldLine({ w }: { w: WorkRow }) {
  const items = w.primary?.items ?? [];
  const [said, setSaid] = useState<Record<string, string>>({});
  const answer = (item: string, outcome: "done" | "now") => {
    const all = item === "*" ? items.filter((i) => !i.said && !said[i.id]).map((i) => i.id) : [item];
    const mark = (v?: string) => setSaid((s) => { const n = { ...s }; for (const id of all) { if (v) n[id] = v; else delete n[id]; } return n; });
    mark(outcome === "done" ? "Marked as gone out" : "On its way");
    void runAction("effects.restored", { card: w.id, item, outcome }).catch((e: Error) => { mark(); toast(t("Didn't go through"), { description: e.message, status: "error" }); });
  };
  const at = (iso: string) => new Date(iso).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  const left = items.filter((i) => !i.said && !said[i.id]).length;
  return (
    <div className="flex min-w-0 flex-col gap-2 border-b border-separator-border py-3 last:border-b-0">
      <div className="flex min-w-0 flex-col gap-2 sm:flex-row sm:items-center sm:gap-3">
        <div className="flex min-w-0 flex-1 items-start gap-2.5">
          <span className="pt-0.5"><AgentTag agent={w.agent} name={false} state="stopped" /></span>
          <span className="flex min-w-0 flex-col">
            <span className="text-body-medium text-text-primary">{t("These may already have gone out")}</span>
            <span className="text-body-2-regular text-text-tertiary">{w.primary?.made ? t("You restored the backup from {when}. Say which went out, so nothing goes twice.", { when: at(w.primary.made) }) : t("You restored an earlier backup. Say which went out, so nothing goes twice.")}</span>
          </span>
        </div>
        {left > 1 && <div className="shrink-0"><Primary compact label={t("All went out")} variant="secondary" onClick={() => answer("*", "done")} /></div>}
      </div>
      <ul className="flex flex-col ps-8">
        {items.map((i) => { const s = i.said ?? said[i.id]; return (
          <li key={i.id} className="flex min-w-0 flex-col gap-2 border-t border-separator-border py-2 sm:flex-row sm:items-center sm:gap-3">
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="text-body-regular break-words text-text-primary">{i.title}</span>
              {i.when && <span className="text-body-2-regular text-text-tertiary">{at(i.when)}</span>}
            </span>
            {s ? <Done>{tx(s)}</Done> : (
              <span className="flex shrink-0 flex-wrap gap-2">
                <Primary compact label={t("It went out")} variant="secondary" onClick={() => answer(i.id, "done")} />
                <Primary compact label={t("Send it now")} variant="secondary" onClick={() => answer(i.id, "now")} />
              </span>
            )}
          </li>
        ); })}
      </ul>
    </div>
  );
}

/** The work itself in columns: what each item is, whose, and its own buttons on the card. */
function WorkColumns({ rows, teammate }: { rows: WorkRow[]; teammate?: boolean }) {
  const [all, setAll] = useState<WorkGroup[]>([]);
  const cols = GROUPS.filter(([g]) => g !== "waiting" || rows.some((w) => w.group === g));
  return (
    <div role="region" aria-label={t("Work board")} tabIndex={0} data-work-board="" className="grid min-w-0 grid-cols-1 items-start gap-3 @2xl:auto-cols-[minmax(15rem,1fr)] @2xl:grid-flow-col @2xl:grid-cols-none @2xl:overflow-x-auto">
      {cols.map(([g, label]) => {
        const list = g === "needs" ? needsOrder(rows) : rows.filter((w) => w.group === g);
        const shown = all.includes(g) ? list : list.slice(0, 20);
        return (
          <section key={g} aria-label={tx(label)} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-2">
            <h3 className="flex items-center gap-1.5 px-1.5 pt-1 text-body-medium text-text-secondary">{tx(label)}<span className="text-text-tertiary tabular-nums">{list.length}</span></h3>
            {shown.map((w, i) => (
              <div key={w.id} className="min-w-0 rounded-xl bg-background-primary-default px-3 shadow-xs">
                {g === "needs" && w.primary?.items ? <HeldLine w={w} /> : <WorkLine w={w} lead={g === "needs" && i === 0} teammate={teammate} card />}
              </div>
            ))}
            {list.length > shown.length && <button type="button" onClick={() => setAll([...all, g])} className="min-h-11 cursor-pointer px-1.5 text-start text-body-2-medium text-accent-600 hover:underline">{t("Show {count} more", { count: list.length - shown.length })}</button>}
            {!list.length && <p className="px-1.5 pb-2 text-body-2-regular text-text-tertiary">{g === "needs" ? t("Nothing needs you") : g === "running" ? t("Nothing running") : g === "scheduled" ? t("Nothing scheduled") : t("Nothing finished this week yet")}</p>}
          </section>
        );
      })}
    </div>
  );
}

function WorkLine({ w, teammate, lead, card }: { w: WorkRow; teammate?: boolean; lead?: boolean; /** On the board: words above, buttons under them. */ card?: boolean }) {
  const { openArtifact, openSettings } = useFrame(); const router = useRouter();
  const [done, setDone] = useState<string | false>(false);
  // The button runs on the server (what the card was made with); the line says what happened.
  const decide = (choice: "primary" | "secondary") => { setDone(choice === "primary" ? t("Done") : t("Not now"));
    void decideWork(w.id, choice).then((r) => setDone(r.said)).catch((e: Error) => { setDone(false); toast(t("Didn't go through"), { description: e.message, status: "error" }); }); };
  const readonly = teammate && w.agent === "abm";
  // Scheduled work is the shared Schedule editor (pattern 5): the same one as in the profile and on the thing. Its
  // when comes from the same schedule list Activity shows, so both say the same days and time.
  const sched = useActivity().schedules.find((s) => w.id === s.id || w.id.endsWith(s.id) || s.what === w.title);
  const schedules = useView("frame.schedules").data?.rows ?? [];
  // Its controls save on the server and show what the server took; not found: read-only.
  const saved = schedules.find((x) => x.id === sched?.id);
  const [change, setChange] = useState(false);
  if (w.group === "scheduled" && card && !change) return (
    <div className="flex min-w-0 flex-col gap-2 py-3">
      <span className="flex min-w-0 items-start gap-2.5"><span className="pt-0.5"><AgentTag agent={w.agent} name={false} /></span><span className="flex min-w-0 flex-col"><span className="text-body-medium break-words text-text-primary">{w.name ?? w.title}</span><span className="text-body-2-regular text-text-tertiary">{tx(sched?.when ?? w.sub ?? "")}</span></span></span>
      {sched && <span><Primary compact label={t("Change")} variant="secondary" onClick={() => setChange(true)} /></span>}
    </div>
  );
  if (w.group === "scheduled") return <div><ScheduleEditor id={saved?.id ?? sched?.id} name={w.title} price={sched?.price ?? w.sub?.match(/\$[\d.]+(?: a run)?/)?.[0]} value={saved?.value ?? scheduleFrom(sched?.when ?? w.sub ?? "", sched?.state === "off")} nextAt={saved?.nextAt} tz={saved?.tz} readOnly={readonly || !sched}
    onChange={sched ? (value) => runAction("frame.updateSchedule", { id: sched.id, value }).catch((e: Error) => { toast(t("Didn't save"), { description: e.message, status: "error" }); throw e; }) : undefined}
    onRunNow={sched ? () => runAction("frame.runSchedule", { id: sched.id }).catch((e: Error) => { toast(t("Didn't start"), { description: e.message, status: "error" }); throw e; }) : undefined}
    onSkip={sched ? (undo) => runAction("frame.skipSchedule", { id: sched.id, undo }).catch((e: Error) => { toast(t("Couldn't skip"), { description: e.message, status: "error" }); throw e; }) : undefined} /></div>;
  // Something to read (a draft, a plan): one "Review" button that opens it. A card that runs something on
  // the server (Approve $0.25 / Not now) keeps its own two buttons.
  const opens = w.group === "needs" && !!w.primary?.open;
  const go = (open: string) => router.push(`/agent/${w.agent}?open=${encodeURIComponent(open)}`);
  const older = w.older ?? [];
  return (
    <div className={cx("flex min-w-0 flex-col gap-2 border-b border-separator-border py-3 last:border-b-0", !card && "sm:flex-row sm:items-center sm:gap-3")}>
      <div className="flex min-w-0 flex-1 items-start gap-2.5">
        <span className="pt-0.5"><AgentTag agent={w.agent} name={false} state={w.group === "running" ? "thinking" : w.group === "waiting" ? "waiting" : w.group === "done" ? "done" : w.urgent === "stopped" ? "stopped" : w.group === "needs" ? "needs" : "idle"} /></span>
        <span className="flex min-w-0 flex-col">
          <span className="text-body-medium break-words text-text-primary">{w.name ?? w.title}{readonly && <span className="ms-2 text-body-2-regular text-text-tertiary">{"Sarah's"}</span>}</span>
          {w.sub && <span className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary">{w.group === "running" && <RunningDot />}{tx(w.sub ?? "")}</span>}
          {w.group === "needs" && !done && !readonly && BUDGET_STOP.test(w.sub ?? "") && <BudgetStop />}
          {older.length > 0 && (
            <details className="text-body-2-regular text-text-tertiary">
              <summary className="cursor-pointer py-0.5 hover:text-text-secondary">{tn(older.length, "{count} older version", "{count} older versions")}</summary>
              <ul className="flex flex-col gap-0.5 ps-4 pt-1">
                {older.map((o) => <li key={o.id}><button type="button" onClick={() => go(o.open)} className="cursor-pointer text-start hover:text-text-primary hover:underline">{o.name}</button></li>)}
              </ul>
            </details>
          )}
        </span>
      </div>
      {done ? <Done>{tx(done)}</Done> : readonly ? <span className="text-body-2-regular text-text-tertiary">{"Sarah decides this"}</span> : (
        <div className="flex shrink-0 flex-wrap items-center gap-2">
          {opens && <Primary compact label={w.primary!.label === "Publish" ? t("Publish") : t("Review")} variant={lead ? "primary" : "secondary"} onClick={() => go(w.primary!.open!)} />}
          {w.group === "needs" && !opens && w.primary && <Primary compact label={tx(w.primary.label)} price={w.primary.price} variant={lead ? "primary" : "secondary"} onClick={() => decide("primary")} />}
          {/* A budget at its alert or used up: where its limit is. */}
          {w.group === "needs" && w.id.startsWith("budget:") && <Primary compact label={t("Open budgets")} variant="secondary" onClick={() => openSettings("wallet")} />}
          {w.group === "needs" && !opens && w.secondary && <Primary compact label={tx(w.secondary.label)} price={w.secondary.price} variant="secondary" onClick={() => w.secondary!.open ? go(w.secondary!.open) : decide("secondary")} />}
          {/* Demo only: there's no stop or remind action on the server yet, so a real company doesn't get these buttons. */}
          {w.group === "running" && !liveCompany() && <Primary label={t("Stop")} variant="ghost" onClick={() => setDone(t("Stopped"))} />}
          {w.group === "waiting" && !liveCompany() && w.who && <Primary label={t("Remind {value1}", { value1: w.who })} variant="secondary" onClick={() => setDone(t("Reminded {value1}", { value1: w.who }))} />}
          {w.group === "done" && <Primary label={t("Open")} variant="ghost" onClick={() => openArtifact("activity")} />}
        </div>
      )}
    </div>
  );
}

/** Needs-you items by the chat (project) they came from, the biggest first; one project (or none) = one plain list. */
function byProject(list: WorkRow[]): [string, WorkRow[]][] {
  // A heading only where a chat made two or more things (re-test: one-item groups under the chat's first words, cut
  // mid-word, were noise); the rest stay one list.
  const m = new Map<string, WorkRow[]>();
  for (const w of list) { const k = w.project ?? ""; m.set(k, [...(m.get(k) ?? []), w]); }
  const named = [...m.entries()].filter(([k, v]) => k && v.length > 1);
  if (!named.length) return [["", list]];
  const inNamed = new Set(named.flatMap(([, v]) => v.map((w) => w.id)));
  const rest = list.filter((w) => !inNamed.has(w.id));
  return [...named.sort((a, b) => b[1].length - a[1].length).map(([k, v]) => [projectName(k), v] as [string, WorkRow[]]), ...(rest.length ? [["", rest] as [string, WorkRow[]]] : [])];
}
/** A chat's title as a heading: first letter up, and a title cut mid-word ends on a whole word with "…". */
function projectName(k: string): string {
  let s = k.trim();
  if (s.length >= 40 && !/[.!?)]$/.test(s)) s = `${s.replace(/\s+\S*$/, "")}…`;
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** The one count line (the count was said three times): "13 waiting for your OK · 2 running · 3 scheduled". */
function countLine(n: (g: WorkGroup) => number): string {
  const parts = [n("needs") ? t("{count} waiting for your OK", { count: n("needs") }) : t("Nothing waiting for your OK"), n("running") ? t("{count} running", { count: n("running") }) : "", n("waiting") ? t("{count} waiting on someone", { count: n("waiting") }) : "", n("scheduled") ? t("{count} scheduled", { count: n("scheduled") }) : ""];
  return parts.filter(Boolean).join(" · ");
}

export function WorkView({ variant }: { variant?: string }) {
  const workRows = useWork().rows; const allWork = () => workRows;
  const { state } = useFrame();
  const [q, setQ] = useState("");
  const [who, setWho] = useState<"mine" | "everyone">(variant === "teammate" ? "mine" : "everyone");
  const [agent, setAgent] = useState<AgentKey | "all">("all");
  const [view, setView] = useState<"list" | "board">(variant && variant !== "board" ? "list" : "board");
  const [shut, setShut] = useState<Set<WorkGroup>>(new Set(["done"]));
  // "Schedules": only the scheduled jobs; each row opens its editor.
  const [onlySched, setOnlySched] = useState(variant === "schedules");
  const huge = variant === "huge";
  const rows = useMemo(() => {
    let base = variant === "empty" || variant === "new" ? allWork().filter((w) => w.group === "running" || w.group === "scheduled") : allWork();
    if (huge) base = [...base, ...Array.from({ length: 30 }, (_, i): WorkRow => ({ id: `h${i}`, agent: (["linkedin", "outbound", "search", "abm"] as const)[i % 4], group: "needs", title: `Approve post ${i + 1}: renewal tips`, sub: "Draft ready", primary: { label: "Approve" } }))];
    return base.filter((w) => (agent === "all" || w.agent === agent) && (!q || `${w.title} ${w.sub}`.toLowerCase().includes(q.toLowerCase())));
  }, [variant, agent, q, huge, workRows]); // eslint-disable-line react-hooks/exhaustive-deps
  const count = (g: WorkGroup) => (huge && g === "needs" ? 212 : rows.filter((w) => w.group === g).length); // not-a-count: counts of the rows after the agent and search filters
  if (variant === "loading") return <div className="flex flex-col gap-4"><PanelTitle title={t("Work")} /><Skeleton rows={5} /></div>;
  const board = view === "board";
  return (
    <div className={cx("flex flex-col gap-4", state.expanded && !board && "mx-auto w-full max-w-[1040px]")}>
      <PanelTitle title={t("Work")} sub={rows.length ? countLine(count) : undefined}
        right={
          <SegmentedControl aria-label={t("View")} selectedKeys={new Set([view])} onSelectionChange={(k) => setView(String([...k][0] ?? "list") as "list" | "board")}>
            <SegmentedControlItem id="board">{t("Board")}</SegmentedControlItem>
            <SegmentedControlItem id="list">{t("List")}</SegmentedControlItem>
          </SegmentedControl>
        } />
      {/* The desktop app, after the laptop slept: when, and the way to keep them running. */}
      <SleptLine />
      {variant === "new" && <Card title={t("3 things to finish setup")} meta={t("Only what your agents need next")}><Line>{t("Connect Search Console (for Search) · Connect LinkedIn (for LinkedIn) · Run your first Search keyword plan")}{shownPrice("search.keywords") ? ` · ${shownPrice("search.keywords")}` : ""}</Line></Card>}
      <div className="flex flex-col gap-2">
        <Search q={q} setQ={setQ} label={t("Search work")} />
        <div className="flex flex-wrap items-center gap-2">
          <SegmentedControl aria-label={t("Whose")} selectedKeys={new Set([who])} onSelectionChange={(k) => setWho(String([...k][0] ?? "everyone") as "mine" | "everyone")}>
            <SegmentedControlItem id="mine">{t("Mine")}</SegmentedControlItem>
            <SegmentedControlItem id="everyone">{t("Everyone")}</SegmentedControlItem>
          </SegmentedControl>
          <button type="button" aria-pressed={onlySched} onClick={() => setOnlySched(!onlySched)} className={cx("flex h-9 shrink-0 cursor-pointer items-center rounded-full px-3 text-body-medium max-lg:h-11", onlySched ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary ring-1 ring-inset ring-border-button-default hover:bg-background-secondary-hover")}>{t("Schedules")}</button>
          <div className="min-w-0 flex-1"><AgentFilter value={agent} onChange={setAgent} /></div>
        </div>
      </div>
      {!board && !onlySched && !q && agent === "all" && <Projects />}
      {board && !onlySched && rows.length > 0 ? <WorkColumns rows={rows} teammate={variant === "teammate"} /> : !GROUPS.some(([g]) => (!onlySched || g === "scheduled") && count(g) > 0) ? (
        // One line for why it's empty and the one step, never a stack of empty groups.
        q || agent !== "all" || onlySched
          ? <Empty title={t("Nothing matches")} line={onlySched ? t("No schedules here. Ask an agent to run something every week.") : t("Try another agent or search.")} />
          : <Empty title={t("No work yet")} line={t("Ask an agent for something in the chat and it shows here.")} />
      ) : GROUPS.filter(([g]) => (!onlySched || g === "scheduled") && count(g) > 0).map(([g, label]) => {
        const list = g === "needs" ? needsOrder(rows) : rows.filter((w) => w.group === g);
        const n = count(g);
        const open = onlySched || !shut.has(g);
        return (
          <section key={g} className="flex flex-col gap-1.5">
            <button type="button" aria-expanded={open} onClick={() => { const s = new Set(shut); if (open) s.add(g); else s.delete(g); setShut(s); }}
              className="flex min-h-9 cursor-pointer items-center gap-1.5 px-1 text-start text-body-medium text-text-secondary">
              <RiArrowRightSLine className={cx("size-4 transition-transform", open && "rotate-90")} aria-hidden />{tx(label)}<span className="text-text-tertiary tabular-nums">{n}</span>
            </button>
            {open && (list.length ? (g === "needs" ? byProject(list) : [["", list] as [string, WorkRow[]]]).map(([project, items], pi) => (
              <div key={project || "-"} className="flex flex-col gap-1">
                {project && <span className="px-1 pt-1 text-body-2-medium text-text-secondary">{project}<span className="ms-1.5 text-text-tertiary tabular-nums">{items.length}</span></span>}
                <div className="flex flex-col rounded-2xl bg-background-secondary-default px-3">
                  {items.slice(0, huge ? 20 : 50).map((w, i) => w.group === "needs" && w.primary?.items ? <HeldLine key={w.id} w={w} /> : <WorkLine key={w.id} w={w} lead={pi === 0 && i === 0} teammate={variant === "teammate"} />)}
                  {huge && g === "needs" && <button type="button" className="min-h-11 cursor-pointer py-2 text-start text-body-medium text-accent-600 hover:underline">{t("Show 192 more")}</button>}
                </div>
              </div>
            )) : null)}
          </section>
        );
      })}
    </div>
  );
}

/** The goals the Chief runs, as projects: each one's steps, who does them and what they made. */
function Projects() {
  const plans = (useView("chief.plans").data?.rows ?? []).filter((p) => p.state !== "draft");
  const [open, setOpen] = useState<string | null>(null);
  if (!plans.length) return null;
  return (
    <section className="flex flex-col gap-1.5">
      <h3 className="px-1 text-body-medium text-text-secondary">{t("Projects")}<span className="ms-1.5 text-text-tertiary tabular-nums">{plans.length}</span></h3>
      <div className="flex flex-col gap-2">
        {plans.map((p) => {
          const isOpen = open === p.id;
          return (
            <div key={p.id} className="flex flex-col gap-2">
              <button type="button" aria-expanded={isOpen} onClick={() => setOpen(isOpen ? null : p.id)}
                className="flex min-h-11 cursor-pointer items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2 text-start">
                <RiArrowRightSLine className={cx("size-4 shrink-0 transition-transform", isOpen && "rotate-90")} aria-hidden />
                <span className="min-w-0 flex-1 truncate text-body-medium text-text-primary">{tx(p.title)}</span>
                <span className="shrink-0 text-body-2-regular text-text-tertiary tabular-nums">
                  {planState(p)}{p.when ? ` · ${whenShown(p.when)}` : ""}
                </span>
              </button>
              {isOpen && <PlanCard p={p} />}
            </div>
          );
        })}
      </div>
    </section>
  );
}

/* ================================================================ Board */

const COLS: [BoardCard["col"], string, string][] = [["ideas", msg("Ideas"), ""], ["planned", msg("Planned"), msg("Nothing planned")], ["progress", msg("In progress"), msg("Nothing running")], ["turn", msg("Your turn"), msg("All caught up")], ["live", msg("Live"), msg("Nothing live yet")]];

function BoardColumns({ compact = false, variant, adding = false, onAdded }: { compact?: boolean; variant?: string; adding?: boolean; onAdded?: () => void }) {
  const BOARD = useBoard();
  const [idea, setIdea] = useState("");
  const addIdea = () => {
    const next = [{ id: `idea-${Date.now()}`, agent: "chief" as AgentKey, title: idea.trim(), col: "ideas" as const }, ...cards];
    setCards(next); setIdea(""); onAdded?.();
    void runAction("frame.saveBoard", { cards: next }).catch((e: Error) => { setCards(cards); toast(t("Didn't save the idea"), { description: e.message, status: "error" }); });
  };
  const [cards, setCards] = useState<BoardCard[]>(variant === "empty" ? [] : BOARD);
  const [drag, setDrag] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<BoardCard | null>(variant === "confirm" ? BOARD[3]! : null);
  const [snap, setSnap] = useState<string | null>(variant === "blocked" ? "b8" : null);
  const drop = (col: BoardCard["col"]) => {
    const c = cards.find((x) => x.id === drag); setDrag(null); if (!c || c.col === col) return;
    if (c.col === "turn" && col === "live") { setSnap(c.id); return; }
    if (col === "progress" && c.price) { setConfirm({ ...c, col }); return; }
    setCards(cards.map((x) => (x.id === c.id ? { ...x, col } : x)));
  };
  return (
    <div className={cx("flex flex-col gap-3", !compact && "lg:h-full")}>
      {confirm && (
        <Card title={t("Write the brief: {value1}", { value1: confirm.title })} footer={<><Primary label={t("Start")} price={confirm.price} onClick={() => { setCards(cards.map((x) => (x.id === confirm.id ? { ...x, col: "progress" } : x))); setConfirm(null); }} /><Primary label={t("Cancel")} variant="ghost" onClick={() => setConfirm(null)} /></>}>
          <Line>{t("Moving it to In progress starts Search on it.")}</Line>
        </Card>
      )}
      {snap && <Warn>{t("Approve the outline first. “Clause library guide” went back to Your turn.")}</Warn>}
      <div role="region" aria-label={t("Board columns")} tabIndex={0} className={cx("grid min-w-0 gap-3", compact ? "grid-cols-1 @2xl:grid-flow-col @2xl:auto-cols-[minmax(13rem,1fr)] @2xl:grid-cols-none @2xl:overflow-x-auto" : "grid-cols-1 lg:grid-flow-col lg:auto-cols-[minmax(13rem,1fr)] lg:grid-cols-none lg:overflow-x-auto")}>
        {COLS.map(([col, label, empty]) => {
          const list = cards.filter((c) => c.col === col);
          const n = variant === "huge" && col === "ideas" ? 340 : list.length;
          // The Search keyword plan's own price (lib/job-price), the same figure Search shows; never a fixed number.
          const emptyLine = col === "ideas" ? t("No ideas yet. Run your first Search keyword plan{value1}", { value1: shownPrice("search.keywords") ? ` · ${shownPrice("search.keywords")}` : "" }) : empty;
          return (
            <section key={col} onDragOver={(e) => e.preventDefault()} onDrop={() => drop(col)} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-2">
              <p className="flex items-center gap-1.5 px-1.5 pt-1 text-body-medium whitespace-nowrap text-text-secondary">{tx(label)}<span className="text-text-tertiary tabular-nums">{n}</span></p>
              {adding && col === "ideas" && (
                <div className="flex flex-col gap-2 rounded-xl bg-background-primary-default p-2 shadow-xs">
                  <input aria-label={t("New idea")} autoFocus value={idea} onChange={(e) => setIdea(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter" && idea.trim()) addIdea(); }} placeholder={t("What's the idea?")} className="h-10 rounded-lg bg-background-secondary-default px-2.5 text-body-regular text-text-primary outline-none ring-1 ring-transparent focus:ring-2 focus:ring-border-focus-ring" />
                  <div className="flex gap-1"><Primary label={t("Add idea")} disabled={!idea.trim()} onClick={addIdea} /><Primary label={t("Cancel")} variant="ghost" onClick={() => { setIdea(""); onAdded?.(); }} /></div>
                </div>
              )}
              {list.map((c) => (
                <div key={c.id} draggable onDragStart={() => setDrag(c.id)} className={cx("flex cursor-grab flex-col gap-1.5 rounded-xl bg-background-primary-default p-3 shadow-xs", snap === c.id && "ring-1 ring-inset ring-[color:var(--bg-background-secondary-default text-text-secondary-text)]")}>
                  <span className="text-body-medium text-text-primary">{c.title}</span>
                  <span className="flex flex-wrap items-center gap-x-2 gap-y-1 text-body-2-regular text-text-tertiary"><AgentTag agent={c.agent} />{c.who && <span>· {c.who}</span>}{c.due && <span>· {c.due}</span>}</span>
                </div>
              ))}
              {variant === "huge" && col === "ideas" && <button type="button" className="min-h-9 cursor-pointer px-1.5 text-start text-body-2-medium text-accent-600 hover:underline">{t("Show top 20 of 340")}</button>}
              {!list.length && <p className="px-1.5 pb-2 text-body-2-regular text-text-tertiary">{tx(emptyLine)}</p>}
            </section>
          );
        })}
      </div>
    </div>
  );
}

export function BoardView({ variant }: { variant?: string }) {
  const [who, setWho] = useState("everyone");
  const [adding, setAdding] = useState(false);
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Board")} sub={t("Drag a card to move it · starting work shows its price first")}
        right={<div className="flex items-center gap-2"><SegmentedControl aria-label={t("Whose")} selectedKeys={new Set([who])} onSelectionChange={(k) => setWho(String([...k][0]))}><SegmentedControlItem id="everyone">{t("Everyone")}</SegmentedControlItem><SegmentedControlItem id="mine">{t("Mine")}</SegmentedControlItem><SegmentedControlItem id="none">{t("Unassigned")}</SegmentedControlItem></SegmentedControl><Primary label={t("Add idea")} variant="secondary" onClick={() => setAdding(true)} /></div>} />
      <BoardColumns variant={variant} adding={adding} onAdded={() => setAdding(false)} />
    </div>
  );
}

/* ================================================================ Activity */

function ScheduleRow({ s }: { s: Schedule }) {
  const { openArtifact, openSettings } = useFrame();
  const [on, setOn] = useState(s.state !== "off");
  // On / off saves on the server (with the schedule's own settings) and shows what the server took.
  const value = (useView("frame.schedules").data?.rows ?? []).find((x) => x.id === s.id)?.value;
  const turn = (next: boolean) => {
    if (!value) { toast(t("Didn't save"), { description: t("Open the schedule to change it"), status: "error" }); return; }
    setOn(next);
    void runAction("frame.updateSchedule", { id: s.id, value: { ...value, on: next } }).catch((e: Error) => { setOn(!next); toast(t("Didn't save"), { description: e.message, status: "error" }); });
  };
  const [ran, setRan] = useState<"" | "busy" | "started">(""); const [skipped, setSkipped] = useState("");
  const runNow = () => { setRan("busy"); void runAction("frame.runSchedule", { id: s.id }).then(() => setRan("started")).catch((e: Error) => { setRan(""); toast(t("Didn't start"), { description: e.message, status: "error" }); }); };
  const edge = "";
  return (
    <div className={cx("flex min-w-0 flex-col gap-2 border-b border-separator-border py-3 pe-3 last:border-b-0 sm:flex-row sm:items-center sm:gap-3", edge)}>
      <span className="flex min-w-0 flex-1 items-start gap-2.5">
        <span className="pt-0.5"><AgentTag agent={s.agent} name={false} /></span>
        <span className="flex min-w-0 flex-col">
          <span className="text-body-medium text-text-primary">{s.what} · {whenShown(s.when)}</span>
          <span className="text-body-2-regular text-text-tertiary">{tx(s.note ?? (s.state === "locked" ? t("Set by your GTM Engineers team") : ""))}</span>
        </span>
      </span>
      {s.state === "locked" ? <span className="text-body-2-regular text-text-tertiary">{t("Set by your GTM Engineers team")}</span>
        : s.state === "connect" ? <Primary label={t("Connect")} variant="secondary" onClick={() => openArtifact("connections")} />
        : (
          <span className="flex items-center gap-3">
            {on && s.state !== "money" && (skipped ? <Primary label={t("Skipped · next {skipped} · Undo", { skipped })} variant="ghost" onClick={() => void runAction("frame.skipSchedule", { id: s.id, undo: true }).then(() => setSkipped("")).catch((e: Error) => toast(t("Couldn't undo"), { description: e.message, status: "error" }))} />
              : <Primary label={t("Skip next")} variant="ghost" title={t("The run after it becomes next")} onClick={() => void runAction("frame.skipSchedule", { id: s.id }).then((r) => setSkipped(r.nextAt ? new Date(r.nextAt).toLocaleString("en-US", { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) : "later")).catch((e: Error) => toast(t("Couldn't skip"), { description: e.message, status: "error" }))} />)}
            {on && s.state !== "money" && (ran === "started" ? <Done>{t("Started")}</Done> : <Primary label={t("Run now")} price={(s.price ?? "").split(" ·")[0]!.replace(" a run", "")} variant="ghost" disabled={ran === "busy"} onClick={runNow} />)}
            {s.state === "money" && walletOn() && <Primary label={t("Add money")} variant="secondary" onClick={() => openSettings("wallet")} />}
            <Toggle label={t("{value1} on", { value1: s.what })} on={on} onChange={turn} />
          </span>
        )}
    </div>
  );
}

/** The runs on screen as a CSV file. */
/** When a run happened, in this computer's own time ("Fri 10:15 PM"), the same clock as the greeting and the brief. */
const runWhen = (r: { when: string; at?: string }) => (r.at ? new Date(r.at).toLocaleString(undefined, { weekday: "short", hour: "numeric", minute: "2-digit" }) : r.when);

function downloadRuns(runs: { what: string; agent: string; when: string; at?: string; why: string; tool?: string; cost: string }[]) {
  const cell = (v: string) => `"${v.replace(/"/g, '""')}"`;
  const csv = [[t("What"), t("Agent"), t("When"), t("Why"), t("Tool"), t("Cost")], ...runs.map((r) => [r.what, r.agent, runWhen(r), r.why, r.tool ?? "", r.cost])].map((row) => row.map(cell).join(",")).join("\n");
  const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" })); a.download = "activity.csv"; a.click(); URL.revokeObjectURL(a.href);
}

/** Nothing was charged: no amount beside it. */
const free = (cost: string) => !Number(cost.replace(/[^\d.]/g, ""));

export function ActivityView({ variant }: { variant?: string }) {
  const activity = useActivity();
  const RUNS = activity.rows;
  const SCHEDULES = activity.schedules;
  const { state } = useFrame();
  const [open, setOpen] = useState<string | null>(null);
  const router = useRouter();
  const [, setView] = useAgentView();
  const here = usePathname();
  // A run asked for in a chat opens that chat at that message.
  const toChat = (r: Run) => {
    const agent = r.chatAgent ?? r.agent; const href = agent === "chief" ? "/agent" : `/agent/${agent}`;
    openChat(agent, r.chat!);
    if (here === href) setView(undefined); else router.push(href);
    jumpToMessage(r.said ?? "", r.saidLater);
  };
  const [why, setWhy] = useState("all");
  if (variant === "empty") return <div className="flex flex-col gap-4"><PanelTitle title={t("Activity")} /><Empty title={t("Nothing has run yet.")} line={t("Your first runs show here.")} /></div>;
  const live = !!liveCompany();
  const runs = variant === "huge" ? [{ id: "hz", what: "Rank check ran 12 times", agent: "search" as const, when: "This month", cost: "$0.96", tool: "DataForSEO", why: "Schedule" }, ...RUNS] : RUNS;
  return (
    <div className={cx("flex flex-col gap-4", state.expanded && "mx-auto w-full max-w-[1040px]")}>
      {live ? <>
        <PanelTitle title={t("Activity")} sub={tn(runs.length, "{count} run", "{count} runs")} />
      </> : <>
      <PanelTitle title={t("Activity")} sub={variant === "huge" ? t("212 runs this month") : t("7 runs this week")} right={<Primary label={t("Download CSV")} variant="ghost" onClick={() => downloadRuns(runs)} />} />
      <Group>
        <Row label={t("Spent this month")} value="$412.30" sub={t("of $2,500 across team budgets")} />
        {walletOn() && <Row label={t("Wallet")} value="$87.70" sub={t("Auto top-up off")} />}
        <Row label={t("Next run")} value="Mon 6:00" sub={t("Rank check · Search · $0.08")} />
      </Group>
      </>}
      <Group title={t("Schedules")} action={variant === "noschedules" ? undefined : <span className="text-body-2-regular text-text-tertiary">{SCHEDULES.length}</span>}>
        {variant === "noschedules" ? <p className="py-4 pe-3 text-body-regular text-text-secondary">{t("No schedules on. Agents offer them when there's something to watch.")}</p> : SCHEDULES.map((s) => <ScheduleRow key={s.id} s={s} />)}
      </Group>
      <section className="flex flex-col gap-1.5">
        <div className="flex flex-wrap items-center justify-between gap-2 px-1">
          <p className="text-body-medium text-text-secondary">{t("Runs")}</p>
          <SegmentedControl aria-label={t("Why it ran")} selectedKeys={new Set([why])} onSelectionChange={(k) => setWhy(String([...k][0]))}>
            <SegmentedControlItem id="all">{t("All")}</SegmentedControlItem><SegmentedControlItem id="asked">{t("Asked")}</SegmentedControlItem><SegmentedControlItem id="schedule">{t("Scheduled")}</SegmentedControlItem>
          </SegmentedControl>
        </div>
        <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
          {runs.filter((r) => why === "all" || (why === "schedule" ? r.why === "Schedule" : r.why !== "Schedule")).map((r) => (
            <div key={r.id} className="border-b border-separator-border last:border-b-0">
              <button type="button" aria-expanded={r.chat ? undefined : open === r.id} title={r.chat ? t("Open this chat") : undefined} onClick={() => (r.chat ? toChat(r) : setOpen(open === r.id ? null : r.id))} className="group/run flex min-h-[52px] w-full cursor-pointer items-center gap-3 py-2.5 pe-3 text-start">
                <AgentTag agent={r.agent} name={false} />
                <span className="flex min-w-0 flex-1 flex-col"><span className="line-clamp-2 text-body-regular text-text-primary">{r.what}</span><span className="truncate text-body-2-regular text-text-tertiary">{runWhen(r)} · {tx(r.why)}{r.tool ? ` · ${r.tool}` : ""}{r.failed ? ` · ${t("Failed")}` : ""}</span></span>
                {free(r.cost) ? null : <span className="text-body-medium text-text-primary tabular-nums">{r.cost}</span>}
                {r.chat && <span className="flex shrink-0 items-center text-body-2-regular text-text-secondary group-hover/run:text-text-primary">{t("Open chat")}<RiArrowRightSLine className="size-4" aria-hidden /></span>}
              </button>
              {open === r.id && !r.chat && (
                <p className="pb-3 pe-3 ps-8 text-body-2-regular text-text-secondary">{r.failed ? tx(r.failed) : r.at ? t("Finished {when}.", { when: new Date(r.at).toLocaleString(undefined, { weekday: "long", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) }) : tx(r.when)}</p>
              )}
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
