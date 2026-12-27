"use client";
// Chief of staff's header-switcher views: Dashboard is the results view
// across every agent (stat cards, pipeline by week, the breakdown by agent); Work and Library are the existing lists
// with one quiet line on top whose numbers come from what's listed. Registered once from patterns-seed.ts.
import { ForToday } from "./suggestions-panel";
import { RiBarChart2Line, RiBookShelfLine, RiListCheck3, RiPulseLine } from "@remixicon/react";
import {
  addIntents, addViews, ChartCard, EmptyState, ClayTable, goView, Loaded, LibraryView, ResultsLayout, useFrame, useView, ViewFocus, type TRow,
} from "@/components/agent-ui/kit";
import { useWork, workCounts } from "./frame-api";
import { Primary } from "./ui";
import { WorkView } from "./views-work";
import { msg, t, tn } from "@/lib/i18n";

const quiet = "inline-flex h-9 cursor-pointer items-center rounded-lg px-2.5 text-body-medium text-text-secondary hover:bg-background-tertiary-default hover:text-text-primary max-lg:h-11";
const plural = (k: number, one: string, many = `${one}s`) => `${k} ${k === 1 ? one : many}`;

/* ---------------------------------------------------------------- dashboard */

function DashboardView() {
  const { openArtifact } = useFrame();
  // The morning brief and For today live here and in the menu bar, never in a chat.
  return <div className="flex flex-col gap-6"><ForToday /><Loaded q={useView("chief.dashboard")}>{(d) => {
    // No CRM yet (or its first sync isn't in): say so with the one step that fills it, never sample numbers.
    if (d.summary.empty || !d.summary.stats.length) {
      const why = d.summary.empty ?? "crm";
      const crm = d.summary.crmName && d.summary.crmName !== "CRM" ? d.summary.crmName : t("your CRM");
      return <div className="mx-auto w-full max-w-[760px] py-6">
        <EmptyState icon={RiBarChart2Line}
          title={why === "loading" ? t("{crm} is loading its first deals", { crm }) : why === "failing" ? t("{crm} stopped syncing", { crm }) : t("Connect your CRM to see pipeline")}
          hint={why === "loading" ? t("Pipeline, deals won and where they came from show here once it's in. This can take a few minutes.") : why === "failing" ? t("Reconnect it to see pipeline again.") : t("Pipeline created, deals won and where they came from show here, from your own CRM.")}
          action={why === "loading" ? undefined : <Primary label={why === "failing" ? t("Reconnect {crm}", { crm }) : t("Connect your CRM")} onClick={() => openArtifact("connections")} />} />
      </div>;
    }
    // Only the lines that have numbers (the company's own dashboard has one line: all pipeline).
    const has = (k: "abm" | "search") => d.summary.chart.data.some((p) => p[k] > 0);
    const series = [{ key: "all" as const, label: msg("All agents"), color: "blue" as const }, ...(has("abm") ? [{ key: "abm" as const, label: "ABM", color: "sky" as const }] : []), ...(has("search") ? [{ key: "search" as const, label: msg("Search"), color: "indigo" as const }] : [])];
    return <ResultsLayout
      stats={d.summary.stats}
      chart={<ChartCard title={t("Pipeline created a week")} value={d.summary.chart.value} caption={d.summary.chart.caption} data={d.summary.chart.data}
        series={series} className="h-[260px]" />}>
      <ClayTable spec={{ ...d.summary.table, rows: d.rows, views: [{ id: "all", label: msg("All") }], title: (r: TRow) => ({ title: String(r.cells.agent ?? "") }), phoneKeep: false, fit: true }} />
    </ResultsLayout>;
  }}</Loaded></div>;
}

/* ---------------------------------------------------------------- work */

function WorkFocus() {
  // One count line (the list's own, beside List/Board), no floating "See activity" (Activity is under More).
  return <WorkView />;
}

/* ---------------------------------------------------------------- library */

/** The Library in plain words ("1 saved thing in 1 kind · 0 rows · 3 schedules" said nothing): what's in it,
 *  by kind, in the words of its tabs: "Everything your agents saved: 4 drafts · 10 accounts · 6 competitors". */
function libraryLine(l: { byKind: Record<string, number>; schedules: number }): string[] {
  const k = (n: string) => l.byKind[n] ?? 0;
  const parts = [
    k("Drafts") && tn(k("Drafts"), "{count} draft", "{count} drafts"),
    k("Lists") && tn(k("Lists"), "{count} list", "{count} lists"),
    k("Accounts") && t("target accounts"),
    k("People") && t("buying groups"),
    k("Competitors") && tn(k("Competitors"), "{count} competitor", "{count} competitors"),
    k("Keywords") && t("keywords"),
    k("AI prompts") && t("AI prompts"),
    k("Pages") && t("landing pages"),
    l.schedules && tn(l.schedules, "{count} schedule", "{count} schedules"),
  ].filter(Boolean) as string[];
  return parts.length ? [t("Everything your agents saved: {list}", { list: parts.join(" · ") })] : [t("Nothing saved yet. What your agents write and find is kept here.")];
}

function LibraryFocus() {
  const l = useView("frame.library").data?.summary;
  return <>
    <ViewFocus facts={l ? libraryLine(l) : []} />
    <LibraryView />
  </>;
}

/* ---------------------------------------------------------------- register */

addViews("chief", [
  { id: "dashboard", label: msg("Dashboard"), open: "results", contract: "chief.dashboard", icon: RiBarChart2Line, placeholder: msg("Ask about results…"), render: () => <DashboardView /> },
  { id: "work", label: msg("Work"), open: "work", contract: "frame.work", icon: RiListCheck3, count: () => workCounts()?.needs || undefined, noAsk: true, render: () => <WorkFocus /> },
  { id: "library", label: msg("Library"), open: "library", contract: "frame.library", icon: RiBookShelfLine, placeholder: msg("Ask about the Library…"), render: () => <LibraryFocus /> },
  // Activity was only inside Work: its own view, the same Activity page.
  { id: "activity", label: msg("Activity"), open: "activity", contract: "frame.activity", icon: RiPulseLine, placeholder: msg("Ask about what ran…") },
]);
addIntents([
  { id: "chief:view:activity", label: msg("Activity"), agent: "chief", sub: msg("Chief of staff › Activity"), phrases: ["activity", "activity log", "what ran", "run history", "what did the agents do"], go: () => goView("chief", "activity"), howTo: [msg("Open Chief of staff, pick Activity (or type “activity”)."), msg("Each run shows when, what it cost and why; open one for its steps.")] },
  { id: "chief:view:dashboard", label: msg("Dashboard"), agent: "chief", sub: msg("Chief of staff › Dashboard"), phrases: ["dashboard", "results", "show results", "how are we doing", "pipeline"], go: () => goView("chief", "dashboard"), howTo: [msg("Open Chief of staff, pick Dashboard (or type “dashboard”)."), msg("Pipeline, meetings, won and cost per opportunity against last quarter, pipeline by week, then each agent's share.")] },
  { id: "chief:view:work", label: msg("Work"), agent: "chief", sub: msg("Chief of staff › Work"), phrases: ["work", "my work", "what needs me", "to do"], go: () => goView("chief", "work"), howTo: [msg("Open Chief of staff, pick Work (or type “work”)."), msg("What needs you first, then running, waiting, scheduled and done.")] },
  { id: "chief:view:playbooks", label: msg("Playbooks"), agent: "chief", sub: msg("Chief of staff › Playbooks"), phrases: ["playbooks", "playbook", "new playbook", "write a playbook"], go: () => { window.location.assign("/agent/playbooks"); }, howTo: [msg("Press + › New playbook, or open Playbooks in the sidebar."), msg("Write each step on its own line. We'll build it and tell you anything we can't do yet.")] },
  { id: "chief:view:library", label: msg("Library"), agent: "chief", sub: msg("Chief of staff › Library"), phrases: ["library", "saved things", "my lists"], go: () => goView("chief", "library"), howTo: [msg("Open Chief of staff, pick Library (or type “library”)."), msg("Every saved list, keyword set, prompt set and page set; open one for its table.")] },
]);
