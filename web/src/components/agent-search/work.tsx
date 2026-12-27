"use client";
import { t, msg, tx } from "@/lib/i18n";

// Search Work: needs you · running · waiting · scheduled · done, as an artifact beside the chat (the owner's
// fix: Work never swaps the page). Decisions are answered in place; Open shows the thing in the panel.
import {
  RiArrowDownSLine, RiArrowRightSLine, RiArticleLine, RiCalendarScheduleLine, RiFileList3Line, RiGitPullRequestLine, RiKey2Line,
  RiLineChartLine, RiLinksLine, RiSearchLine, RiSparkling2Line, RiUserSearchLine, RiWallet3Line,
} from "@remixicon/react";
import { useMemo, useState, type ComponentType } from "react";
import { SegmentedControl, SegmentedControlItem } from "@/components/agent-ui/base/segmented-control/segmented-control";
import { RunningDot, useFrame, WorkCounts } from "@/components/agent-ui/kit";
import { LoadFailed } from "@/components/agent-frame/ui";
import { cx } from "@/components/agent-ui/utils/cx";
import { useMyEmail } from "./support";
import { isLive } from "@/lib/mode";
import { useStore } from "@/lib/store";
import { act } from "./workspace";
import { searchWork, type WorkGroup, type WorkItem } from "./model";
import { WorkButtons } from "./chat";
import { PanelTitle, usePrice } from "./ui";
import { ScheduleRow, useSearchSchedules } from "./schedules";
import { articleStepLine } from "./flows";
import { BrandMark, SiteLogo } from "./logos";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
const KIND_ICON: Record<WorkItem["kind"], Icon> = {
  brief: RiFileList3Line, draft: RiArticleLine, publish: RiArticleLine, pr: RiGitPullRequestLine, plan: RiCalendarScheduleLine, connect: RiLinksLine,
  money: RiWallet3Line, page: RiArticleLine, check: RiLineChartLine, keywords: RiKey2Line, competitor: RiUserSearchLine, ai: RiSparkling2Line, suggest: RiKey2Line,
};
const GROUPS: [WorkGroup, string][] = [["needs", msg("Needs you")], ["running", msg("Running")], ["waiting", msg("Waiting on someone")], ["scheduled", msg("Scheduled")], ["done", msg("Done this week")]];

export function WorkView() {
  const s = useStore(); const me = useMyEmail();
  const { openArtifact, state } = useFrame();
  const planPrice = usePrice("search.plan");
  const compPrice = usePrice("search.competitor_research", Math.max(1, s.competitors.filter((c) => c.on).length));
  const sched = useSearchSchedules();
  const all = useMemo(() => searchWork(s, me, act, isLive(), planPrice, compPrice), [s, me, planPrice, compPrice]);
  const planned = s.pages.filter((p) => p.state === "queued");
  const [q, setQ] = useState("");
  const [view, setView] = useState<"list" | "board">("list");
  const [shut, setShut] = useState<Set<WorkGroup>>(new Set(["done"]));
  const items = all.filter((w) => !q || `${w.title} ${w.sub ?? ""} ${w.status ?? ""}`.toLowerCase().includes(q.toLowerCase()));
  const count = (g: WorkGroup) => (g === "scheduled" ? (sched.list ?? []).length : all.filter((w) => w.group === g).length);
  const open = (w: WorkItem) => (w.open ? openArtifact(w.open) : w.href && window.location.assign(w.href));
  const board = view === "board" && state.expanded;
  return (
    // The board uses the whole width; the list reads best at a page width, centred.
    <div className={state.expanded && !board ? "mx-auto flex w-full max-w-[1040px] flex-col gap-4" : "contents"}>
      <PanelTitle title={t("Search work")} sub={<WorkCounts needs={count("needs")} running={count("running")} />}
        right={state.expanded ? (
          <SegmentedControl aria-label={t("View")} selectedKeys={new Set([view])} onSelectionChange={(k) => setView(String([...k][0] ?? "list") as "list" | "board")}>
            <SegmentedControlItem id="list">{t("List")}</SegmentedControlItem>
            <SegmentedControlItem id="board">{t("Board")}</SegmentedControlItem>
          </SegmentedControl>
        ) : undefined} />
      <label className="mx-1 flex h-11 items-center gap-2 rounded-full bg-background-primary-default px-3 shadow-xs ring-1 ring-border-button-default focus-within:ring-2 focus-within:ring-border-focus-ring lg:h-10">
        <RiSearchLine className="size-4 shrink-0 text-foreground-icon-tertiary" aria-hidden />
        <input aria-label={t("Search work")} placeholder={t("Search work")} value={q} onChange={(e) => setQ(e.target.value)} className="min-w-0 flex-1 bg-transparent text-body-regular text-text-primary outline-none" />
      </label>
      {board ? (
        <div className="grid grid-cols-1 gap-3 lg:grid-cols-5">
          {GROUPS.map(([g, label]) => (
            <section key={g} className="flex min-w-0 flex-col gap-2 rounded-2xl bg-background-secondary-default p-2">
              {/* Same counts and rows as the list (the board said Scheduled 0 next to a list of 2). */}
              <h3 className="flex items-center gap-1.5 px-1.5 pt-1 text-body-medium text-text-secondary">{tx(label)}<span className="text-text-tertiary tabular-nums">{g === "scheduled" ? (sched.list ?? []).length : items.filter((w) => w.group === g).length}</span></h3>
              {g === "scheduled" ? <>
                {(sched.list ?? []).map((c) => <ScheduleRow key={c.key} c={c} post={sched.post} card />)}
                {planned.length > 0 && <button type="button" onClick={() => openArtifact("plan")} className="rounded-xl bg-background-secondary-default px-3 py-2 text-start text-body-2-regular text-text-secondary hover:bg-background-primary-hover">{t("{value1} {value2} planned · open the plan", { value1: planned.length, value2: planned.length === 1 ? "page" : "pages" })}</button>}
              </> : items.filter((w) => w.group === g).map((w) => <BoardCard key={w.id} w={w} onOpen={() => open(w)} />)}
            </section>
          ))}
        </div>
      ) : GROUPS.map(([g, label]) => {
        const list = items.filter((w) => w.group === g);
        if (g === "scheduled") return (
          <section key={g} className="flex flex-col gap-2">
            <h3 className="flex min-h-8 items-center gap-1.5 px-1 text-body-medium text-text-secondary">{t("Scheduled")} <span className="text-body-2-regular text-text-tertiary tabular-nums">{(sched.list ?? []).length}</span></h3>
            {sched.failed && !sched.list && <LoadFailed what={t("your schedules")} onRetry={() => void sched.load()} />}
            {(sched.list ?? []).map((c) => <ScheduleRow key={c.key} c={c} post={sched.post} />)}
            {planned.length > 0 && (
              <button type="button" onClick={() => openArtifact("plan")} className="flex min-h-11 cursor-pointer items-center gap-3 rounded-2xl bg-background-secondary-default px-3 py-2.5 text-start hover:bg-background-primary-hover">
                <span className="flex min-w-0 flex-1 flex-col"><span className="text-body-medium text-text-primary">{t("{value1} {value2} planned", { value1: planned.length, value2: planned.length === 1 ? "page" : "pages" })}</span><span className="text-body-2-regular text-text-tertiary">{t("They start at your pace; dates and order are in the plan")}</span></span>
                <RiArrowRightSLine className="size-5 text-foreground-icon-tertiary" aria-hidden />
              </button>
            )}
          </section>
        );
        if (!list.length) return null;
        const isShut = shut.has(g) && !q;
        return (
          <section key={g} className="flex flex-col gap-2">
            <button type="button" onClick={() => setShut((x) => { const n = new Set(x); if (n.has(g)) n.delete(g); else n.add(g); return n; })} aria-expanded={!isShut}
              className="flex min-h-11 cursor-pointer items-center gap-1.5 rounded-lg px-1 text-start lg:min-h-8">
              <RiArrowDownSLine className={cx("size-4 text-foreground-icon-tertiary transition-transform", isShut && "-rotate-90")} aria-hidden />
              <span className="text-body-medium text-text-secondary">{tx(label)}</span>
              <span className="text-body-2-regular text-text-tertiary tabular-nums">{list.length}</span>
            </button>
            {!isShut && list.map((w) => <WorkCard key={w.id} w={w} onOpen={() => open(w)} />)}
          </section>
        );
      })}
      {!items.length && <p className="px-1 text-body-regular text-text-tertiary">{q ? t("Nothing matches.") : t("Nothing here yet. Write an article or run the keyword plan to start.")}</p>}
    </div>
  );
}

/** A board card, the frame's calm style: white card, title, one quiet line; the item opens on click. */
function BoardCard({ w, onOpen }: { w: WorkItem; onOpen: () => void }) {
  return (
    <button type="button" onClick={onOpen} className="flex cursor-pointer flex-col gap-1.5 rounded-xl bg-background-primary-default p-3 text-start shadow-xs hover:bg-background-primary-hover">
      <span className="text-body-medium text-text-primary">{w.title}</span>
      {(w.status || w.sub) && <span className="flex items-center gap-1.5 text-body-2-regular text-text-tertiary">{w.group === "running" && <RunningDot />}<span className="line-clamp-2">{w.status || w.sub}</span></span>}
    </button>
  );
}

function WorkCard({ w, onOpen, compact = false }: { w: WorkItem; onOpen: () => void; compact?: boolean }) {
  const Icon = KIND_ICON[w.kind];
  // A page's job shows the same numbered step as its flow card in the chat.
  const s = useStore();
  const page = w.open?.startsWith("page:") ? s.pages.find((x) => x.id === w.open!.slice(5)) : undefined;
  const step = page ? articleStepLine(s, page) : "";
  // Logos where the job is about someone else's site or a tool: a competitor, a pitch, a pull request, your AI.
  const site = /^(comp|so):/.test(w.id) ? w.id.split(":").slice(1).join(":") : "";
  const mark = w.kind === "pr" ? "GitHub" : w.kind === "connect" ? (/search console/i.test(w.title) ? "Search Console" : "") : "";
  return (
    <div className="flex flex-col gap-1.5 rounded-2xl bg-background-secondary-default px-3 py-2.5">
      <div className="flex items-start gap-3">
        {site ? <SiteLogo domain={site} size={32} className="mt-0.5" /> : mark ? <BrandMark name={mark} size={32} className="mt-0.5" /> : <span className="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-lg bg-background-secondary-default text-foreground-icon-secondary"><Icon className="size-4" aria-hidden /></span>}
        <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 cursor-pointer flex-col items-start text-start">
          <span className="text-body-medium text-text-primary">{w.title}</span>
          {w.sub && <span className="line-clamp-2 text-body-2-regular text-text-tertiary">{w.sub}</span>}
          {step && <span className="mt-0.5 text-caption-1-medium text-accent-600 tabular-nums">{step}</span>}
          {w.status && (
            <span className="mt-1 flex items-center gap-1.5 text-body-2-regular text-text-secondary">
              {w.group === "running" && <RunningDot />}{tx(w.status)}
            </span>
          )}
        </button>
        {!compact && (w.open || w.href) && (
          <button type="button" onClick={onOpen} aria-label={t("Open {value1}", { value1: w.title })} className="flex size-11 shrink-0 cursor-pointer items-center justify-center rounded-lg text-foreground-icon-tertiary hover:bg-background-secondary-hover lg:size-8">
            <RiArrowRightSLine className="size-5" aria-hidden />
          </button>
        )}
      </div>
      {w.group === "needs" || w.primary ? <div className="ps-11 max-sm:ps-0"><WorkButtons w={w} onOpen={onOpen} quiet /></div> : null}
    </div>
  );
}
