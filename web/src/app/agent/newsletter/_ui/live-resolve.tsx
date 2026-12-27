"use client";
import { t } from "@/lib/i18n";
// A real company's own versions of Newsletter's panels, by id. Used by spec.tsx's resolve, its first
// jobs and the header views before the demo's; the demo never reaches these (they answer only for a signed-in company).
// Lazy imports keep the live panels out of the spec → patterns import chain. Kinds answered here are on live-gate's
// READY.newsletter list.
//   issues, issue, plan          the company's issues (live.tsx); issue:<id> the issue (live-issue.tsx: plan, your AI
//                                writes, checks, test, approve → into the company's own Mailchimp or Kit)
//   issue:new                    plans the next issue (old Issues › New issue) and opens it
//   setup, settings              one native panel in LinkedIn's pattern (live-setup.tsx): tool, list, how it goes out
//   report[:<id>], subscribers, another   native panels (live-more.tsx); a tool not connected is one Connect row
import { RiBarChartBoxLine, RiFileList3Line, RiGroupLine, RiMailAddLine, RiMailLine, RiSettings3Line } from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType, ReactNode } from "react";
import { ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";

type P = ComponentType<Record<string, unknown>>;
const LiveIssues = dynamic(() => import("./live").then((m) => m.LiveIssues as P), { loading: () => <ViewSkeleton /> });
const LiveNlSetup = dynamic(() => import("./live-setup").then((m) => m.LiveNlSetup as P), { loading: () => <ViewSkeleton /> });
const LiveIssue = dynamic(() => import("./live-issue").then((m) => m.LiveIssue as P), { loading: () => <ViewSkeleton /> });
const LiveNextIssue = dynamic(() => import("./live-issue").then((m) => m.LiveNextIssue as P), { loading: () => <ViewSkeleton /> });
const LiveSubscribers = dynamic(() => import("./live-more").then((m) => m.LiveSubscribers as P), { loading: () => <ViewSkeleton /> });
const LiveReport = dynamic(() => import("./live-more").then((m) => m.LiveReport as P), { loading: () => <ViewSkeleton /> });
const LiveNewNewsletter = dynamic(() => import("./live-more").then((m) => m.LiveNewNewsletter as P), { loading: () => <ViewSkeleton /> });
const Card = dynamic(() => import("./live").then((m) => m.NlCard as P), { loading: () => null });

/** The kinds this file answers for a real company (live-gate.tsx READY.newsletter lists the same). */
export const LIVE_NEWSLETTER_KINDS = ["issues", "issue", "plan", "report", "results", "subscribers", "setup", "settings", "another"];

/** The chat's card for a first job (setup, plan, review, report, subscribers, another), from the saved newsletter. */
export const liveNlCard = (job: string): ReactNode => <Card job={job} />;
/** The header views' live bodies (header-views.tsx). */
export const liveNlView = (id: "issues" | "plan" | "subscribers" | "results"): ReactNode =>
  id === "subscribers" ? <LiveSubscribers /> : id === "results" ? <LiveReport /> : <LiveIssues />;

/** The real-company panel for a Newsletter id, or null (the demo's). */
export function liveNewsletterArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", a = ""] = id.split(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: ReactNode): FrameArtifact => ({ id, label, icon, content, wide: true, bleed: false });
  // A demo variant in the id ("issue:writing", "plan:thin") isn't a saved issue: those open the list.
  const saved = a && !/^(writing|readonly|settings|mobile|loading|blocked|scheduled|draft|waiting|thin|max|huge|empty|two|7d|failed|first)$/.test(a) ? a : "";
  switch (kind) {
    case "issues": case "plan": return art(t("Issues"), RiFileList3Line, <LiveIssues />);
    case "issue":
      if (saved === "new") return art(t("Next issue"), RiMailLine, <LiveNextIssue />);
      return saved ? art(t("Issue"), RiMailLine, <LiveIssue key={saved} id={saved} />) : art(t("Issues"), RiFileList3Line, <LiveIssues />);
    case "report": case "results": return art(t("Report"), RiBarChartBoxLine, <LiveReport key={saved} id={saved || undefined} />);
    case "subscribers": return art(t("Subscribers"), RiGroupLine, <LiveSubscribers />);
    // Set-up and settings are one panel (set-up until "Plan the first issue", then settings), not wide, like LinkedIn's.
    case "setup": case "settings": return { id, label: kind === "setup" ? t("Set up the newsletter") : t("Newsletter settings"), icon: RiSettings3Line, content: <LiveNlSetup />, wide: false, bleed: false };
    case "another": return art(t("New newsletter"), RiMailAddLine, <LiveNewNewsletter />);
    default: return null;
  }
}
