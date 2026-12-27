"use client";
import { t, tx, msg, tn } from "@/lib/i18n";

// Plan, Ideas and Work states Phase A adds (flows.md F5, F10, F15, F16, S19): the page ⋯ menu, merge, removed pages,
// calendar drag, a 203-page plan; hidden ideas, the buying-stage filter and sort, the plan running / stopped; Work with
// stopped jobs first, running rows with cost so far, waiting on someone (Q24 A group names); the profile's autonomy
// and notifications (F22).
import { RiArrowRightSLine, RiDragMove2Line, RiMoreLine, RiSearchLine } from "@remixicon/react";
import { useMemo, useState, type ReactNode } from "react";
import { SettingsCard, SettingsRow, SettingsSectionLabel } from "@/components/agent-ui/application/settings/settings-rows";
import { Select, SelectItem } from "@/components/agent-ui/base/select/select";
import { Switch } from "@/components/agent-ui/base/switch/switch";
import { AgentAvatar, RunningDot, Status, WorkCounts, useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { Bar, Done } from "@/components/agent-frame/ui";
import { SceneDialog, type DialogId } from "./views-doc";
import { CalmTabs, PanelTitle, Primary, Quiet } from "../ui";
import { ToolsLine } from "./chat";
import { HUGE_PLAN, PLAN_TOOLS, REMOVED } from "./fixtures";

const n = (x: number) => x.toLocaleString("en-US");

/** A static open menu (the gallery can't hold a real popover open on a phone): the same items as the page's ⋯. */
function OpenMenu({ items }: { items: [string, string?][] }) {
  return (
    <div role="menu" aria-label={t("Page actions")} className="w-full max-w-[300px] self-end rounded-2xl bg-background-primary-default p-1.5 shadow-dropdown ring-1 ring-black/5">
      {items.map(([l, hint]) => <div role="menuitem" key={l} className={cx("flex min-h-11 cursor-pointer flex-col justify-center rounded-xl px-3 py-1.5 hover:bg-background-secondary-hover lg:min-h-9", /Remove/.test(l) && "text-text-secondary")}><span className="text-body-regular">{tx(l)}</span>{hint && <span className="text-body-2-regular text-text-tertiary">{hint ? tx(hint) : undefined}</span>}</div>)}
    </div>
  );
}

export function PlanState({ variant }: { variant: string }) {
  const [q, setQ] = useState("");
  const [back, setBack] = useState<Set<string>>(new Set());
  const [merge, setMerge] = useState("p2");
  const [merged, setMerged] = useState<string | null>(null);
  const [more, setMore] = useState(40);
  if (variant === "menu") return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={"Auto-renewal clauses"} sub={t("auto renewal clause · 1,900 SV · KD 18 · planned for Dec 9")} right={<span className="flex size-9 items-center justify-center rounded-full bg-background-secondary-hover text-foreground-icon-secondary max-lg:size-11" aria-hidden><RiMoreLine className="size-[18px]" /></span>} />
      <OpenMenu items={[[t("Move to the top of the plan")], [t("Start on a day"), t("Dec 9 · change it")], [t("Merge with another page"), t("When two pages chase one keyword")], [t("Pause")], [t("Back to ideas")], [t("Mark as done"), t("Already on your site")], [t("Remove from plan"), t("Kept 90 days · Bring back any time")]]} />
    </div>
  );
  if (variant === "merge") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Merge two pages")} sub={t("2 pages compete for “contract renewal”: Google shows one of them")} />
      <div role="radiogroup" aria-label={t("Keep")} className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {([["p1", "Contract renewal checklist", "/guides/contract-renewal-checklist · #12 · 9 clicks"], ["p2", t("How to manage contract renewals"), "/guides/contract-renewals · #18 · 3 clicks"]] as const).map(([id, textValue, s]) => (
          <button key={id} type="button" role="radio" aria-checked={merge === id} onClick={() => setMerge(id)} className="flex min-h-14 cursor-pointer items-center gap-3 border-b border-separator-border py-2 pe-3 text-start last:border-b-0">
            <span className={cx("flex size-5 shrink-0 items-center justify-center rounded-full ring-1 ring-inset", merge === id ? "bg-accent-500 ring-accent-500" : "ring-border-button-default")}>{merge === id && <span className="size-2 rounded-full bg-white" />}</span>
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-regular text-text-primary">{t("Fold into: {t}", { t: textValue })}</span><span className="text-body-2-regular text-text-tertiary">{s}</span></span>
          </button>
        ))}
      </div>
      <p className="px-1 text-body-2-regular text-text-secondary">{t("The other page's best parts go into this one; its address redirects here. You review the merged draft before anything changes.")}</p>
      {merged ? <Done onUndo={() => setMerged(null)}>{tx(merged)}</Done>
        : <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Merge them")} price="$0.04" onClick={() => setMerged(t("Merging · the merged draft comes to you for review"))} /><Primary label={t("Keep both")} variant="secondary" onClick={() => setMerged(t("Kept both pages"))} /></div>}
    </div>
  );
  if (variant === "removed") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Removed from the plan")} sub={t("Kept 90 days, then deleted")} />
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {REMOVED.map((r) => (
          <div key={r.id} className="flex min-h-[60px] flex-wrap items-center gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.title}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} · removed {value2} · {value3}", { value1: r.kw, value2: r.when, value3: r.left })}</span></span>
            {back.has(r.id) ? <span className="flex items-center gap-1"><Status size="sm" tone="good">{t("Back in the plan")}</Status><Quiet onClick={() => setBack(new Set([...back].filter((x) => x !== r.id)))}>{t("Undo")}</Quiet></span> : <Primary label={t("Bring back")} variant="secondary" onClick={() => setBack(new Set([...back, r.id]))} />}
          </div>
        ))}
      </div>
    </div>
  );
  if (variant === "calendar") {
    const days = Array.from({ length: 35 }, (_, i) => i - 1);
    const items: Record<number, [string, string][]> = { 6: [["Contract renewal checklist", "In review"]], 8: [["Auto-renewal clauses", "Planned"]], 13: [["Clause library guide", "Needs your OK"]], 15: [["NDA template refresh", "Planned"]], 20: [["Evergreen contracts", "Planned"]], 22: [["Redlining guide", "Planned"]] };
    return (
      <div className="flex flex-col gap-3">
        <PanelTitle title={t("December")} sub={<><span className="max-sm:hidden">{t("2 pages a week at your pace · drag a page to change its day")}</span><span className="sm:hidden">{t("2 pages a week at your pace · change days on a computer")}</span></>} />
        {/* Phone: the month as a list; dragging to a new day is a desktop job (frame Q25). */}
        <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3 sm:hidden">
          {Object.entries(items).map(([d, xs]) => xs.map(([textValue, st]) => <div key={textValue} className="flex min-h-12 items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0"><span className="w-14 text-body-2-regular tabular-nums text-text-tertiary">{t("Dec {d}", { d })}</span><span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-regular text-text-primary">{textValue}</span><span className="text-body-2-regular text-text-tertiary">{tx(st)}</span></span></div>))}
        </div>
        <div className="grid grid-cols-7 gap-px overflow-hidden rounded-2xl bg-separator-border max-sm:hidden">
          {[t("Mon"), t("Tue"), t("Wed"), t("Thu"), t("Fri"), t("Sat"), t("Sun")].map((d) => <div key={d} className="bg-background-secondary-default px-2 py-2 text-body-2-medium text-text-tertiary">{d}</div>)}
          {days.map((d) => (
            <div key={d} className={cx("min-h-24 bg-background-primary-default p-1.5", d === 10 && "bg-accent-500/8 ring-2 ring-inset ring-accent-500")}>
              <span className={cx("block px-1 text-body-2-regular tabular-nums", d === 5 ? "font-semibold text-accent-600" : d < 1 || d > 31 ? "text-text-tertiary/50" : "text-text-tertiary")}>{d < 1 ? 30 + d : d > 31 ? d - 31 : d}</span>
              {(items[d] ?? []).map(([textValue, s]) => <span key={textValue} className={cx("mt-1 flex flex-col rounded-lg bg-background-secondary-default px-1.5 py-1", d === 8 && "opacity-40")}><span className="truncate text-body-2-medium text-text-primary">{textValue}</span><span className="truncate text-caption-1-regular text-text-tertiary">{s}</span></span>)}
              {d === 10 && <span className="mt-1 flex rotate-[-2deg] items-center gap-1 rounded-lg bg-background-primary-default px-1.5 py-1 text-body-2-medium text-text-primary shadow-dropdown"><RiDragMove2Line className="size-3.5 shrink-0" aria-hidden /><span className="truncate">{"Auto-renewal clauses"}</span></span>}
            </div>
          ))}
        </div>
        <p className="px-1 text-body-2-regular text-text-tertiary max-sm:hidden">{t("Dropping it on Wed Dec 10 moves its start; your pace stays 2 a week, so nothing else moves.")}</p>
      </div>
    );
  }
  // huge (S19 / G91)
  const rows = HUGE_PLAN.filter((r) => !q || r.kw.includes(q.toLowerCase()));
  const counts = HUGE_PLAN.reduce<Record<string, number>>((a, r) => ({ ...a, [r.stage]: (a[r.stage] ?? 0) + 1 }), {});
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Plan")} sub={t("203 pages · {value1} in review · {value2} need your OK · 2 a week", { value1: counts["In review"], value2: counts["Needs your OK"] })} />
      <label className="focus-within:ring-2 focus-within:ring-border-focus-ring flex h-11 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default lg:h-10"><RiSearchLine className="size-4 text-foreground-icon-tertiary" aria-hidden /><input aria-label={t("Search the plan")} value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("Search 203 pages")} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" /></label>
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {rows.slice(0, more).map((r) => (
          <div key={r.id} className="flex min-h-[52px] items-center gap-3 border-b border-separator-border py-2 pe-3 last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col"><span className="truncate text-body-regular text-text-primary">{r.kw}</span><span className="text-body-2-regular tabular-nums text-text-tertiary">{t("{value1} SV · KD {value2}", { value1: n(r.sv), value2: r.kd })}</span></span>
            <Status size="sm" tone={r.stage === "Needs your OK" || r.stage === "In review" ? "neutral" : r.stage === "Published" ? "good" : "neutral"} className="w-[118px] justify-center max-sm:hidden">{r.stage}</Status>
            <span className="w-14 text-end text-body-2-regular tabular-nums text-text-tertiary">{r.date}</span>
          </div>
        ))}
        {rows.length > more && <button type="button" onClick={() => setMore(more + 40)} className="min-h-11 cursor-pointer py-2 pe-3 text-start text-body-2-medium text-accent-600 hover:underline">{t("Show {value1} more of {value2}", { value1: Math.min(40, rows.length - more), value2: rows.length - more })}</button>}
      </div>
    </div>
  );
}

export function IdeasState({ variant }: { variant: string }) {
  const [shown, setShown] = useState(false);
  const [stage, setStage] = useState("all");
  const [sort, setSort] = useState("best");
  const [rerun, setRerun] = useState<string | null>(null);
  const [briefs, setBriefs] = useState<Set<string>>(new Set());
  const [hid, setHid] = useState<Set<string>>(new Set());
  const [unhid, setUnhid] = useState<Set<string>>(new Set());
  const ideas = useMemo(() => [
    { k: "auto renewal clause", sv: 1900, kd: 18, st: msg("Learning"), why: t("Ironclad #6, you don't rank") },
    { k: "ironclad alternative", sv: 590, kd: 26, st: msg("Comparing"), why: t("Buyers comparing · names a competitor") },
    { k: "contract renewal reminder software", sv: 260, kd: 21, st: msg("Choosing a tool"), why: t("From what you sell") },
    { k: "evergreen contract", sv: 2400, kd: 28, st: msg("Learning"), why: t("Your topic: renewals") },
    { k: msg("juro vs ironclad"), sv: 320, kd: 15, st: msg("Comparing"), why: t("Two competitors compared") },
  ].filter((x) => stage === "all" || x.st === stage).sort((a, b) => (sort === "sv" ? b.sv - a.sv : sort === "kd" ? a.kd - b.kd : 0)), [stage, sort]);
  if (variant === "running" || variant === "stopped") return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Ideas")} sub={variant === "running" ? t("Keyword plan · started 1 min ago · $0.06 so far") : t("The keyword plan stopped · Dec 6, 9:14")} />
      {variant === "running" ? (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-4">
          <p className="text-body-medium text-text-primary">{t("Finding keyword ideas")}</p>
          <Bar value={2} max={5} />
          {[t("Read your site"), t("Keywords you and 5 competitors rank for"), t("Keyword numbers (SV, KD)"), t("Group into topics and buying stage"), t("Pick what to write next")].map((x, i) => <p key={x} className={cx("flex items-center gap-2 text-body-regular", i < 2 ? "text-text-secondary" : "text-text-tertiary")}>{i < 1 ? <span className="text-text-secondary">✓</span> : i === 1 ? <RunningDot /> : <span className="size-2 rounded-full bg-background-tertiary-default" />}{x}</p>)}
          <p className="text-body-2-regular text-text-tertiary">{t("About 3 minutes. The ideas show up in the chat when it's done.")}</p>
        </div>
      ) : (
        <div className="flex flex-col gap-3 rounded-2xl bg-background-secondary-default p-4 shadow-[inset_3px_0_0_var(--color-separator-border)]">
          <p className="text-body-medium text-text-primary">{t("The keyword plan stopped")}</p>
          <p className="text-body-regular text-text-secondary">{t("The last run stopped: DataForSEO didn't answer and Ahrefs (backup) was out of capacity. Nothing was charged. It doesn't need Search Console: run it again.")}</p>
          {rerun ? <Done onUndo={() => setRerun(null)}>{rerun}</Done>
            : <div className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Run it again")} price="$0.20" onClick={() => setRerun(t("Running the keyword plan again · about 3 minutes"))} /><Primary label={t("Dismiss")} variant="ghost" onClick={() => setRerun(t("Dismissed"))} /></div>}
        </div>
      )}
    </div>
  );
  return (
    <div className="flex flex-col gap-3">
      <PanelTitle title={t("Ideas")} sub={t("Write next · from the Dec 4 keyword plan")} />
      <CalmTabs items={[["next", t("Write next")], ["opt", t("Optimize")], ["gaps", t("Gaps")], ["out", t("Link outreach")]]} value="next" onChange={() => {}} />
      {variant === "filter" && (
        <div className="flex flex-wrap items-center gap-2">
          <Select aria-label={t("Buying stage")} size="sm" selectedKey={stage} onSelectionChange={(k) => setStage(String(k))} className="w-[190px]">
            {["all", t("Learning"), t("Comparing"), t("Choosing a tool")].map((x) => <SelectItem key={x} id={x}>{x === "all" ? t("Every buying stage") : x}</SelectItem>)}
          </Select>
          <Select aria-label={t("Sort")} size="sm" selectedKey={sort} onSelectionChange={(k) => setSort(String(k))} className="w-[170px]">
            {[["best", t("Best first")], ["sv", t("Most searched")], ["kd", t("Easiest (KD)")]].map(([id, l]) => <SelectItem key={id} id={id}>{tx(l)}</SelectItem>)}
          </Select>
          <span className="ms-auto text-body-2-regular text-text-tertiary">{tn(ideas.length, "{count} idea", "{count} ideas")}</span>
        </div>
      )}
      <div className="flex flex-col rounded-2xl bg-background-secondary-default ps-3">
        {ideas.slice(0, variant === "hidden" ? 3 : 5).filter((x) => !hid.has(x.k)).map((x) => (
          <div key={x.k} className="flex min-h-[60px] flex-wrap items-center gap-3 border-b border-separator-border py-2.5 pe-3 last:border-b-0">
            <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{x.k}</span><span className="text-body-2-regular text-text-tertiary">{t("{value1} SV · KD {value2} · {value3} · {value4}", { value1: n(x.sv), value2: x.kd, value3: x.st, value4: x.why })}</span></span>
            {briefs.has(x.k) ? <span className="flex items-center gap-1"><Status size="sm">{t("Writing the brief")}</Status><Quiet onClick={() => setBriefs(new Set([...briefs].filter((b) => b !== x.k)))}>{t("Undo")}</Quiet></span>
              : <><Primary label={t("Write the brief")} price="$0.04" variant="secondary" onClick={() => setBriefs(new Set([...briefs, x.k]))} /><Quiet onClick={() => setHid(new Set([...hid, x.k]))}>{t("Hide")}</Quiet></>}
          </div>
        ))}
        {hid.size > 0 && <div className="flex min-h-12 items-center gap-2 py-2 pe-3 text-body-2-regular text-text-secondary">{t("{value1} hidden just now", { value1: hid.size })}<Quiet onClick={() => setHid(new Set())}>{t("Show again")}</Quiet></div>}
        {variant === "hidden" && <>
          <button type="button" aria-expanded={shown} onClick={() => setShown(!shown)} className="flex min-h-12 cursor-pointer items-center gap-2 py-2 pe-3 text-start text-body-2-medium text-text-secondary hover:text-text-primary">{t("4 hidden by you · {value1}", { value1: shown ? "Hide them again" : "Show" })}<RiArrowRightSLine className={cx("size-4 transition-transform", shown && "rotate-90")} aria-hidden /></button>
          {shown && ["contract management for startups", t("free contract templates"), "what is an msa", t("docusign alternative")].map((k) => (
            <div key={k} className="flex min-h-12 items-center gap-3 border-t border-separator-border py-2 pe-3 opacity-70">
              <span className="min-w-0 flex-1 text-body-regular text-text-secondary">{k}</span>{unhid.has(k) ? <Status size="sm" tone="good">{t("Back in ideas")}</Status> : <Quiet onClick={() => setUnhid(new Set([...unhid, k]))}>{t("Show again")}</Quiet>}
            </div>
          ))}
        </>}
      </div>
      <ToolsLine c={{ k: "tools", label: t("The plan"), total: "$0.20", steps: PLAN_TOOLS, open: variant === "tools" }} />
    </div>
  );
}

type WRow = { t: string; s: string; b?: ReactNode; tone?: "stop" };
function WorkGroupList({ title, count, rows, blue }: { title: string; count: number; rows: WRow[]; blue?: boolean }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className={cx("flex min-h-8 items-center gap-1.5 px-1 text-body-medium", blue ? "text-accent-600" : "text-text-secondary")}>{title} <span className="text-body-2-regular tabular-nums text-text-tertiary">{count}</span></h3>
      {rows.map((r) => (
        <div key={r.t} className={cx("flex flex-col gap-2 rounded-2xl bg-background-secondary-default px-3 py-2.5 @2xl:flex-row @2xl:items-center @2xl:gap-3", r.tone === "stop" && "shadow-[inset_3px_0_0_var(--color-separator-border)]")}>
          <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{r.t}</span><span className="text-body-2-regular text-text-tertiary">{r.s}</span></span>
          {r.b}
        </div>
      ))}
    </section>
  );
}

/** Work states: stopped jobs first in Needs you (G67), running with cost so far (G68), waiting on someone (G63). */
export function WorkState({ variant }: { variant: string }) {
  const { openArtifact, openSettings } = useFrame();
  const [done, setDone] = useState<Record<string, string>>({});
  const [dialog, setDialog] = useState<{ id: DialogId; n: number } | null>(null);
  const act = (t: string, msg: string) => setDone({ ...done, [t]: msg });
  const open = (id: DialogId) => setDialog({ id, n: (dialog?.n ?? 0) + 1 });
  // A row's buttons, or what happened once one was pressed (with Undo).
  const b = (t: string, node: ReactNode) => done[t] ? <Done onUndo={() => { const d = { ...done }; delete d[t]; setDone(d); }}>{done[t]}</Done> : node;
  return (
    <div className="flex flex-col gap-4">
      {dialog && <SceneDialog key={dialog.n} id={dialog.id} />}
      <PanelTitle title={t("Search work")} sub={<WorkCounts needs={variant === "running" ? 0 : 4} running={variant === "running" ? 3 : 1} />} />
      {variant !== "running" && <WorkGroupList title={t("Needs you")} count={4} blue rows={[
        { t: t("Stopped: the brief for “Contract renewal checklist”"), s: t("DataForSEO didn't answer; Ahrefs (backup) was out of capacity. Nothing was charged."), b: b("brief", <span className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Try again")} price="$0.04" onClick={() => act("brief", t("Trying again · reading the top 10"))} /><Primary label={t("Dismiss")} variant="ghost" onClick={() => act("brief", t("Dismissed"))} /></span>), tone: "stop" },
        { t: t("Add money to finish the keyword plan"), s: t("Needs $0.20, you have $0.04"), b: b("plan", <span className="flex flex-col gap-2 sm:flex-row sm:items-center"><Primary label={t("Add money")} onClick={() => openSettings("wallet")} /><Primary label={t("Try again")} price="$0.20" variant="secondary" onClick={() => act("plan", t("Trying again · about 3 minutes"))} /></span>), tone: "stop" },
        { t: t("Approve the outline: Clause library guide"), s: t("Brief ready · 9 headings · since 9:12"), b: b("outline", <Primary label={t("Approve the outline")} variant="secondary" onClick={() => act("outline", t("Approved · your AI is writing"))} />) },
        { t: t("Review the draft: NDA template refresh"), s: t("Draft ready · 2 to fix"), b: <Primary label={t("Review the draft")} variant="secondary" onClick={() => openArtifact("doc:review", { expand: true })} /> },
      ]} />}
      <WorkGroupList title={t("Running")} count={variant === "running" ? 3 : 1} rows={[
        { t: t("Brief: Contract renewal checklist"), s: t("Reading the top 10 · 6 of 10 · 2 min ago · $0.03 so far"), b: b("run-brief", <span className="flex items-center gap-2"><RunningDot /><Quiet title={t("Stop it; you pay only what's spent")} onClick={() => act("run-brief", t("Stopped · $0.03 spent"))}>{t("Stop")}</Quiet></span>) },
        ...(variant === "running" ? [
          { t: t("Your AI is writing: Auto-renewal clauses"), s: t("Section 3 of 7 · 4 min ago · Free (your plan)"), b: <RunningDot /> },
          { t: t("AI answers check"), s: t("Asking ChatGPT, Gemini and AI Overview · 41 of 90 · $0.09 so far"), b: b("run-ai", <span className="flex items-center gap-2"><RunningDot /><Quiet title={t("Stop it; you pay only what's spent")} onClick={() => act("run-ai", t("Stopped · $0.09 spent"))}>{t("Stop")}</Quiet></span>) },
        ] : []),
      ]} />
      <WorkGroupList title={t("Waiting on someone")} count={2} rows={[
        { t: t("Outline: Auto-renewal clauses"), s: t("Waiting for Jordan to approve · since Tue · reminded today 9:00"), b: b("jordan", <span className="flex flex-wrap items-center gap-1"><Primary label={t("Remind Jordan")} variant="secondary" onClick={() => act("jordan", t("Reminded Jordan · next reminder in an hour at the earliest"))} /><Quiet onClick={() => open("ask-outline")}>{t("Ask someone else")}</Quiet><Quiet onClick={() => act("jordan", t("Approved · your AI is writing"))}>{t("Approve it yourself")}</Quiet></span>) },
        { t: t("Pull request #214: Contract approval workflow"), s: t("Waiting for Dev to merge · since Tue · reminded 2 of 3 times"), b: b("dev", <Primary label={t("Remind Dev")} variant="secondary" onClick={() => act("dev", t("Reminded Dev · that was the last of 3 reminders"))} />) },
      ]} />
      <WorkGroupList title={t("Scheduled")} count={2} rows={[
        { t: t("Rank check"), s: t("Mondays 6:00 · 48 keywords · $0.10 a week"), b: b("rank", <Quiet onClick={() => act("rank", t("Running the rank check now"))}>{t("Run now · $0.10")}</Quiet>) },
        { t: t("AI answers check"), s: t("Off · turns on when you keep questions"), b: <Quiet onClick={() => open("schedule-on")}>{t("Turn on")}</Quiet> },
      ]} />
      <WorkGroupList title={t("Done this week")} count={3} rows={[
        { t: t("Published: Contract approval workflow"), s: "fernway.io/guides/contract-approval-workflow · Tue · $0.08 in all" },
        { t: t("Competitor read: 4 sites"), s: t("Wed · 6 gaps · $0.66") },
        { t: t("Rank check"), s: t("Mon 6:00 · 2 up, 1 down · $0.10") },
      ]} />
    </div>
  );
}

/** Agent profile variants: autonomy per action (G84), notifications (G85). */
export function ProfileVariant({ variant }: { variant: string }) {
  const [outline, setOutline] = useState(true);
  const [ch, setCh] = useState({ email: true, push: true, digest: true });
  return (
    <>
      <div className="flex flex-col items-center gap-2 py-2"><AgentAvatar tint="sky" size="lg" state={variant === "notifications" ? "idle" : "needs"} /><p className="text-body-2-regular text-text-tertiary">fernway.io</p></div>
      {variant === "notifications" ? <>
        <SettingsSectionLabel>{t("Tell me when something needs me")}</SettingsSectionLabel>
        <SettingsCard>
          <SettingsRow label={t("Email")} description={t("sarah@fernway.io · with the buttons to act")}><Switch aria-label={t("Email")} isSelected={ch.email} onChange={(v) => setCh({ ...ch, email: v })} /></SettingsRow>
          <SettingsRow label={t("Phone")} description={t("The GTM Engineers app · needs-you only")}><Switch aria-label={t("Phone")} isSelected={ch.push} onChange={(v) => setCh({ ...ch, push: v })} /></SettingsRow>
          <SettingsRow label={t("Slack")} description={t("Comes later")}><Status size="sm">{t("Later")}</Status></SettingsRow>
        </SettingsCard>
        <SettingsSectionLabel>{t("Weekly digest")}</SettingsSectionLabel>
        <SettingsCard>
          <SettingsRow label={t("Monday digest")} description={t("Rankings, AI answers share, what shipped, what needs you · after the rank check")}><Switch aria-label={t("Monday digest")} isSelected={ch.digest} onChange={(v) => setCh({ ...ch, digest: v })} /></SettingsRow>
        </SettingsCard>
        <p className="px-1 text-body-2-regular text-text-tertiary">{t("Only things that can't move without you notify. Running jobs and ideas stay quiet.")}</p>
      </> : <>
        <SettingsSectionLabel>{t("What it does by itself")}</SettingsSectionLabel>
        <SettingsCard>
          <SettingsRow label={t("Research and checks")} description={t("Free ones run; anything paid asks with its price")}><Select aria-label={t("Research and checks")} size="sm" selectedKey="ask" className="max-w-[170px]"><SelectItem id="ask">{t("Asks with the price")}</SelectItem><SelectItem id="under">{t("Runs under $1")}</SelectItem></Select></SettingsRow>
          <SettingsRow label={t("Approve outlines before writing")} description={outline ? t("Your AI writes after you approve the outline") : t("Outlines go straight to writing · cards say so")}><Switch aria-label={t("Approve outlines before writing")} isSelected={outline} onChange={setOutline} /></SettingsRow>
          <SettingsRow label={t("Draft review")} description={t("Every draft waits for your approval")}><Status size="sm">{t("Always asks")}</Status></SettingsRow>
          <SettingsRow label={t("Naming a competitor")} description={t("Once per competitor per page")}><Status size="sm">{t("Always asks")}</Status></SettingsRow>
          <SettingsRow label={t("Weekly rank check")} description={t("48 keywords · $0.10 a week")}><Status size="sm" tone="good">{t("Runs itself")}</Status></SettingsRow>
          <SettingsRow label={t("AI answers check")} description={t("$0.24 a week · $1.04 a month")}><Select aria-label={t("AI answers check")} size="sm" selectedKey="ask" className="max-w-[170px]"><SelectItem id="ask">{t("Asks first")}</SelectItem><SelectItem id="on">{t("Every Monday")}</SelectItem></Select></SettingsRow>
        </SettingsCard>
        <p className="px-1 text-body-2-regular text-text-tertiary">{t("Only admins change outline approval (Q4). The draft review can't be switched off.")}</p>
      </>}
    </>
  );
}
