"use client";
import { t, msg } from "@/lib/i18n";

// A real company's own versions of Search's tool panels, by id: the old screens' routes in the new look
// (../live-tools.tsx). Used by resolve.tsx (audit, optimize, aisite, tool:*, report, changes), patterns.tsx (content-audit, thing) and the frame's app.tsx (thing); kept apart
// so patterns.tsx doesn't import the demo scenes. The demo never reaches these: they answer only for a signed-in company.
import { RiFileEditLine, RiFileSearchLine, RiLineChartLine, RiMailSendLine, RiRobot2Line, RiToolsLine, RiUserSearchLine } from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType } from "react";
import { ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";

const live = (name: "LiveAiSite" | "LiveAudit" | "LiveOptimize" | "LiveKeywords" | "LiveSerp" | "LivePageCheck") =>
  dynamic(() => import("../live-tools").then((m) => m[name] as ComponentType<Record<string, unknown>>), { loading: () => <ViewSkeleton /> });
const LiveAiSite = live(msg("LiveAiSite")), LiveAudit = live(msg("LiveAudit")), LiveOptimize = live(msg("LiveOptimize")), LiveKeywords = live(msg("LiveKeywords")), LiveSerp = live(msg("LiveSerp")), LivePageCheck = live(msg("LivePageCheck"));
// Competitors (Company › Competitors): each competitor's page and the list (../live-competitors.tsx).
const LiveCompetitor = dynamic(() => import("../live-competitors").then((m) => m.LiveCompetitor), { loading: () => <ViewSkeleton /> });
const LiveCompetitors = dynamic(() => import("../live-competitors").then((m) => m.LiveCompetitors), { loading: () => <ViewSkeleton /> });
// Improve an existing page and link outreach: the company's own Search Console and AI answers.
const LiveImprove = dynamic(() => import("../live-improve").then((m) => m.LiveImprove), { loading: () => <ViewSkeleton /> });
const LiveAiAnswers = dynamic(() => import("../results-views").then((m) => m.AiView), { loading: () => <ViewSkeleton /> });
const LiveMentions = dynamic(() => import("../live-mentions").then((m) => m.LiveMentions), { loading: () => <ViewSkeleton /> });
const dec = (x: string) => { try { return decodeURIComponent(x); } catch { return x; } };
/** The real-company panel for an audit or tool id, or null (the demo's, or an id these don't cover). */
export function liveToolArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", a = "", ...more] = id.split(":"); const rest = dec([a, ...more].join(":"));
  switch (kind) {
    case "audit": case "content-audit": return { id, label: t("Content audit"), icon: RiFileSearchLine, content: <LiveAudit />, wide: true };
    case "optimize": return { id, label: t("Optimize"), icon: RiFileEditLine, content: <LiveOptimize key={id} id={rest || undefined} />, wide: true };
    case "aisite": return { id, label: t("AI site check"), icon: RiRobot2Line, content: <LiveAiSite />, wide: true };
    case "tool": {
      const arg = dec(more.join(":"));
      if (a === "keywords") return { id, label: t("Keyword research"), icon: RiToolsLine, content: <LiveKeywords />, wide: true };
      if (a === "serp") return { id, label: t("SERP analysis"), icon: RiToolsLine, content: <LiveSerp />, wide: true };
      if (a === "pagecheck") return { id, label: t("Page check"), icon: RiToolsLine, content: <LivePageCheck key={id} ask={arg || undefined} />, wide: true };
      return null;
    }
    // A competitor's page (thing:<domain>[:tab], Search's report:<domain>[:tab]); changes:<domain> opens its Changes.
    case "thing": case "report": return a.includes(".") ? { id, label: a, icon: RiUserSearchLine, content: <LiveCompetitor key={id} domain={a} tab={more[0] || undefined} />, wide: true } : null;
    case "changes": return a.includes(".") ? { id, label: a, icon: RiUserSearchLine, content: <LiveCompetitor key={id} domain={a} tab="changes" />, wide: true }
      : { id, label: t("Competitors"), icon: RiUserSearchLine, content: <LiveCompetitors />, wide: true };
    // The demo's "grow" scenes (a rising page, its change, the editor, the watch) are one panel for a company: its pages
    // that could do better, each into the same rewrite as Refresh a page, and the 28-day watch. AI answers and site fixes
    // open their own panels.
    case "grow": case "grow-review": case "grow-edit": case "grow-watch": return { id, label: t("Improve an existing page"), icon: RiLineChartLine, content: <LiveImprove />, wide: true };
    case "grow-ai": return { id, label: t("AI answers"), icon: RiRobot2Line, content: <LiveAiAnswers /> };
    case "grow-fixes": return { id, label: t("Content audit"), icon: RiFileSearchLine, content: <LiveAudit />, wide: true };
    case "outreach": return { id, label: t("Link outreach"), icon: RiMailSendLine, content: <LiveMentions key={id} from="search" domain={rest || undefined} />, wide: true };
    default: return null;
  }
}

