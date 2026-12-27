"use client";
import { t } from "@/lib/i18n";

// The Phase A artifacts by id (?open=<id>). Each id is exact, so real ids (page:<id>, repurpose:<id>, refresh:<url>,
// new:<keyword>) never land here. Phase B wires each view to the store; the ids stay.
import {
  RiArticleLine, RiBarChartBoxLine, RiCalendarScheduleLine, RiFileEditLine, RiFileSearchLine, RiImportLine, RiKey2Line, RiListCheck3,
  RiMailLine, RiRobot2Line, RiSettings3Line, RiShareForwardLine, RiSparkling2Line, RiToolsLine, RiUploadLine, RiUserSearchLine,
} from "@remixicon/react";
import type { FrameArtifact } from "@/components/agent-ui/kit";
import { liveToolArtifact } from "./live-resolve";
import { AuditView, AiSiteCheck, OptimizeItem, OutreachEmail, ToolRun } from "./views-tools";
import { ChangeFeed, CompetitorReport, CompetitorsState } from "./views-report";
import { AiQuestion, AiState, RankingsLarge, RankingsPanel, RankingsState } from "./views-results";
import { AiConnect, ImportState, PublishState, RepurposeState, SetupState, UploadState } from "./views-publish";
import { IdeasState, PlanState, WorkState } from "./views-plan";
import { DocView } from "./views-doc";
import { COMPETITORS } from "./fixtures";
import { PlanUpload } from "../plan-upload";
import { GrowAi, GrowEdit, GrowFixes, GrowReview, GrowWatch, RisingPages } from "./views-grow";

const one = (list: string[], v: string) => list.includes(v);

export function resolveSceneArtifact(id: string): FrameArtifact | null {
  const real = liveToolArtifact(id); if (real) return real;
  const [kind = "", a = "", b = ""] = id.split(":");
  switch (kind) {
    // Any watched site opens its report (Phase A: the fixture's numbers under the site's own name; Phase B reads its snapshot).
    case "report": { if (!a.includes(".")) return null; const c = COMPETITORS.find((x) => x.domain === a); return { id, label: c?.name ?? a, icon: RiUserSearchLine, content: <CompetitorReport key={id} site={a} tab={b || undefined} />, wide: true }; }
    case "changes": return { id, label: t("Competitor changes"), icon: RiUserSearchLine, content: <ChangeFeed open={a || undefined} />, wide: true };
    case "competitors": return one(["reading", "failed", "wallet", "markets", "data-tools"], a) ? { id, label: t("Competitors"), icon: RiUserSearchLine, content: <CompetitorsState variant={a} />, wide: true } : null;
    case "audit": return { id, label: t("Content audit"), icon: RiFileSearchLine, content: <AuditView />, wide: true };
    case "optimize": return { id, label: t("Optimize"), icon: RiFileEditLine, content: <OptimizeItem />, wide: true };
    case "tool": return one(["keywords", "serp", "pagecheck"], a) ? { id, label: a === "serp" ? t("SERP analysis") : a === "pagecheck" ? t("Page check") : t("Keyword research"), icon: RiToolsLine, content: <ToolRun tool={a} />, wide: true } : null;
    case "aisite": return { id, label: t("AI site check"), icon: RiRobot2Line, content: <AiSiteCheck />, wide: true };
    case "outreach": return { id, label: t("Outreach email"), icon: RiMailLine, content: <OutreachEmail />, wide: true };
    case "rankings": return a === "calm" ? { id, label: t("Rankings"), icon: RiBarChartBoxLine, content: <RankingsPanel /> } : a === "large" ? { id, label: t("Rankings"), icon: RiBarChartBoxLine, content: <RankingsLarge />, wide: true } : one(["property", "first-days"], a) ? { id, label: t("Rankings"), icon: RiBarChartBoxLine, content: <RankingsState variant={a} />, wide: true } : null;
    case "ai": return one(["running", "engine-down"], a) ? { id, label: t("AI answers"), icon: RiSparkling2Line, content: <AiState variant={a} />, wide: true } : null;
    case "answers": return { id, label: t("One question"), icon: RiSparkling2Line, content: <AiQuestion />, wide: true };
    case "publish": return one(["wordpress", "webflow", "pr", "pr-closed", "live-failing", "error", "download"], a) ? { id, label: "Contract renewal checklist", icon: RiArticleLine, content: <PublishState key={id} variant={a} />, wide: true, bleed: true } : null;
    case "setup": return one(["github", "github-none", "wordpress", "wordpress-error", "webflow", "test-sent"], a) ? { id, label: t("Setup"), icon: RiSettings3Line, content: <SetupState key={id} variant={a} />, wide: true } : null;
    case "ai-connect": return { id, label: t("Your AI"), icon: RiRobot2Line, content: <AiConnect variant={a || undefined} />, wide: true };
    case "repurposed": return one(["sent", "no-ai"], a) ? { id, label: t("Repurpose"), icon: RiShareForwardLine, content: <RepurposeState variant={a} />, wide: true } : null;
    case "import": return one(["link-failed", "live"], a) ? { id, label: t("Bring in"), icon: RiImportLine, content: <ImportState variant={a} /> } : null;
    case "upload": if (!a) return { id, label: t("Upload a plan"), icon: RiUploadLine, content: <PlanUpload />, wide: true };
      return one(["rows", "private"], a) ? { id, label: t("Upload a plan"), icon: RiUploadLine, content: <UploadState variant={a} />, wide: true } : null;
    case "plan": return one(["menu", "merge", "removed", "calendar", "huge"], a) ? { id, label: t("Plan"), icon: RiCalendarScheduleLine, content: <PlanState key={id} variant={a} />, wide: true, bleed: a === "calendar" } : null;
    case "ideas": return one(["hidden", "filter", "running", "stopped", "tools"], a) ? { id, label: t("Ideas"), icon: RiKey2Line, content: <IdeasState key={id} variant={a} />, wide: true } : null;
    case "work": return one(["stops", "running"], a) ? { id, label: t("Work"), icon: RiListCheck3, content: <WorkState variant={a} />, wide: true } : null;
    case "doc": return one(["review", "v2", "yourself", "unscored", "ready"], a) ? { id, label: t("Draft"), icon: RiFileEditLine, content: <DocView key={id} variant={a as "review"} />, wide: true, bleed: true } : null;
    // Website pilot, step A: grow a rising page on the company's own site.
    case "grow": return { id, label: t("Improve an existing page"), icon: RiBarChartBoxLine, content: <RisingPages />, wide: true };
    case "grow-review": return { id, label: t("Review the change"), icon: RiFileEditLine, content: <GrowReview />, wide: true };
    case "grow-edit": return { id, label: t("Edit the page"), icon: RiFileEditLine, content: <GrowEdit />, wide: true };
    case "grow-ai": return { id, label: t("AI answers"), icon: RiSparkling2Line, content: <GrowAi />, wide: true };
    case "grow-fixes": return { id, label: t("Site fixes"), icon: RiToolsLine, content: <GrowFixes /> };
    case "grow-watch": return { id, label: t("Watching"), icon: RiBarChartBoxLine, content: <GrowWatch key={id} variant={a || undefined} /> };
    default: return null;
  }
}
