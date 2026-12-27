"use client";
import { t, msg, tx } from "@/lib/i18n";

// Every artifact the Search agent opens on the right: an id → what the panel shows. One focused view each;
// anything the panel leaves out is behind "Open full view" (the current screen, a full page load).
import { useState } from "react";
import { cx } from "@/components/agent-ui/utils/cx";
import { AskAis } from "./ask-ais";
import {
  RiArticleLine, RiBarChartBoxLine, RiCalendarScheduleLine, RiFileAddLine, RiFlowChart, RiImportLine, RiKey2Line, RiListCheck3,
  RiRefreshLine, RiSettings3Line, RiShareForwardLine, RiSparkling2Line, RiUserSearchLine, RiChatHistoryLine,
} from "@remixicon/react";
import { PastChats } from "@/components/agent-frame/past-chats";
import dynamic from "next/dynamic";
import { ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { FlowsView } from "./flows";
import { WorkView } from "./work";
import { RankingsView, AiView } from "./results-views";
import { titleFor } from "./titles";
import { RefreshView } from "./refresh-view";
import { resolveSceneArtifact } from "./scenes/resolve";
import { resolvePatternArtifact } from "./patterns";

// The heavy panels (a page and its draft editor, the plan, setup and the one-off views) load when first opened.
const PageView = dynamic(() => import("./page-view").then((m) => m.PageView), { loading: () => <ViewSkeleton /> });
const PlanView = dynamic(() => import("./plan-views").then((m) => m.PlanView), { loading: () => <ViewSkeleton /> });
const IdeasView = dynamic(() => import("./plan-views").then((m) => m.IdeasView), { loading: () => <ViewSkeleton /> });
const SetupView = dynamic(() => import("./more-views").then((m) => m.SetupView), { loading: () => <ViewSkeleton /> });
const CompetitorsView = dynamic(() => import("./more-views").then((m) => m.CompetitorsView), { loading: () => <ViewSkeleton /> });
const ImportView = dynamic(() => import("./more-views").then((m) => m.ImportView), { loading: () => <ViewSkeleton /> });
const NewContentView = dynamic(() => import("./more-views").then((m) => m.NewContentView), { loading: () => <ViewSkeleton /> });
const RepurposeView = dynamic(() => import("./more-views").then((m) => m.RepurposeView), { loading: () => <ViewSkeleton /> });
const RepurposeList = dynamic(() => import("./live-more").then((m) => m.RepurposeList), { loading: () => <ViewSkeleton /> });
const AiDetails = dynamic(() => import("./live-more").then((m) => m.AiDetails), { loading: () => <ViewSkeleton /> });

/** The old one-off mocks now open the shared-pattern views: one way per task. */
function patternId(id: string): string {
  const [k = "", a = ""] = id.split(":");
  if (k === "audit") return "content-audit";
  if (k === "report" && a.includes(".")) return `thing:${a}`;
  if (k === "answers") return "prompt:q1";
  if (id === "rankings:large") return "rankings-detail";
  if (id === "rankings:tracked") return "tracked";
  return id;
}

/** Every panel is the same width, so the chat column doesn't jump when you switch tabs (QA2). */
export function resolveArtifact(id: string): FrameArtifact | null {
  // Phase A views on demo data (competitor report, audit, tool runs, publish states…) by their exact ids first.
  const pid = patternId(id);
  const a = resolvePatternArtifact(pid) ?? resolveSceneArtifact(id) ?? resolveOne(id);
  return a ? { ...a, wide: true } : null;
}
function resolveOne(id: string): FrameArtifact | null {
  const [kind, ...rest] = id.split(":"); const raw = rest.join(":");
  const arg = (() => { try { return decodeURIComponent(raw); } catch { return raw; } })();
  switch (kind) {
    case "work": return { id, label: t("Work"), icon: RiListCheck3, content: <WorkView />, bleed: true };
    // Past chats, the same panel as every other agent's.
    case "chats": return { id, label: t("Past chats"), icon: RiChatHistoryLine, content: <PastChats agent="search" /> };
    case "flows": return { id, label: t("Plays"), icon: RiFlowChart, content: <FlowsView /> };
    case "page": return { id, label: titleFor(arg), icon: RiArticleLine, content: <PageView id={arg} />, wide: true, bleed: true };
    case "plan": return { id, label: t("Plan"), icon: RiCalendarScheduleLine, content: <PlanView />, wide: true, bleed: true };
    case "ideas": return { id, label: t("Ideas"), icon: RiKey2Line, content: <IdeasView />, wide: true };
    case "rankings": return { id, label: t("Rankings"), icon: RiBarChartBoxLine, content: <RankingsView />, wide: true };
    // AI answers: Overview here; Sources, Competitors, Prompts, Fan-out and Volatility are the previous version's
    // finished tabs, shown whole. ai:<tab> opens one.
    case "ai": return { id, label: t("AI answers"), icon: RiSparkling2Line, content: <AiTabs first={arg} />, wide: !!arg && arg !== "overview" };
    case "setup": return { id, label: t("Setup"), icon: RiSettings3Line, content: <SetupView /> };
    case "competitors": return { id, label: t("Competitors"), icon: RiUserSearchLine, content: <CompetitorsView />, wide: true };
    case "import": return { id, label: t("Bring in"), icon: RiImportLine, content: <ImportView /> };
    case "new": return { id, label: t("New content"), icon: RiFileAddLine, content: <NewContentView keyword={arg} /> };
    case "refresh": return { id, label: t("Refresh"), icon: RiRefreshLine, content: <RefreshView url={arg} /> };
    // No page named (an old /repurpose link): every approved or live page, each opening its own repurpose panel.
    case "repurpose": return { id, label: t("Repurpose"), icon: RiShareForwardLine, content: arg ? <RepurposeView id={arg} /> : <RepurposeList key={id} />, wide: true };
    default: return null;
  }
}

/** Summary here; Details has Sources, Competitors and Prompts (live-more.tsx). ai:<tab> opens Details on that tab. */
function AiTabs({ first }: { first?: string }) {
  const [tab, setTab] = useState(first && first !== "overview" ? first : "");
  const tabs: [string, string][] = [["", msg("Summary")], ["ask", msg("Ask the AIs")], [tab && tab !== "ask" ? tab : "sources", msg("Details")]];
  return (
    <div className="flex h-full min-h-0 flex-col gap-3">
      <div role="tablist" className="flex gap-1">{tabs.map(([k, l]) => <button key={l} type="button" role="tab" aria-selected={tab === k} onClick={() => setTab(k)} className={cx("h-9 shrink-0 cursor-pointer rounded-full px-3 text-body-medium whitespace-nowrap max-lg:h-11", tab === k ? "bg-background-secondary-hover text-text-primary" : "text-text-secondary hover:bg-background-secondary-hover")}>{tx(l)}</button>)}</div>
      <div className="min-h-0 flex-1">{!tab ? <AiView /> : tab === "ask" ? <AskAis /> : <AiDetails key={tab} tab={tab} />}</div>
    </div>
  );
}
