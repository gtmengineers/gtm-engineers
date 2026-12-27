"use client";
import { t } from "@/lib/i18n";

// A real company's own versions of PR & Media's panels, by id. Used by spec.tsx's resolve, its first
// jobs and the header views before the demo's; the demo never reaches these (they answer only for a signed-in company).
// Lazy imports keep the live panels out of the spec → patterns import chain. Kinds answered here are on live-gate's
// READY.pr list.
//   ideas, journalists, pitches, coverage   the company's own (live.tsx, on /api/pr/*)
//   pitch:<id>, journalist:<id>              the pitch (approve each, send from your mailbox, follow-up) and the
//                                            journalist, as native panels (live-more.tsx)
//   setup                                    PR settings as a native panel in LinkedIn's pattern (settings.tsx)
//   podcasts, reviews, guest, guestdoc       native panels (live-more.tsx): podcasts and guest sheets, reviews and
//                                            best-of lists, guest posts
// Press requests stay off (the old press desk is hidden, lib/pr-rules.ts PRESS_DESK_ON); "mentions" (the website pilot)
// has no old screen, so both keep the gate's empty state.
import { RiArticleLine, RiAwardLine, RiFileList3Line, RiMailSendLine, RiMegaphoneLine, RiMicLine, RiNewspaperLine, RiSettings3Line, RiTeamLine, RiUserLine } from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType, ReactNode } from "react";
import { ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";

type P = ComponentType<Record<string, unknown>>;
const L = (n: "LivePrIdeas" | "LivePrJournalists" | "LivePrPitches" | "LivePrCoverage") => dynamic(() => import("./live").then((m) => m[n] as P), { loading: () => <ViewSkeleton /> });
const LivePrIdeas = L("LivePrIdeas"), LivePrJournalists = L("LivePrJournalists"), LivePrPitches = L("LivePrPitches"), LivePrCoverage = L("LivePrCoverage");
// Earn mentions: one list with Search's link outreach (components/agent-search/live-mentions.tsx).
const LiveMentions = dynamic(() => import("@/components/agent-search/live-mentions").then((m) => m.PrMentions), { loading: () => <ViewSkeleton /> });
const LivePrSettings = dynamic(() => import("./settings").then((m) => m.LivePrSettings as P), { loading: () => <ViewSkeleton /> });
type I = ComponentType<{ id: string }>;
const M = (n: "LivePrPodcasts" | "LivePrReviews" | "LivePrGuestPosts") => dynamic(() => import("./live-more").then((m) => m[n] as P), { loading: () => <ViewSkeleton /> });
const LivePrPodcasts = M("LivePrPodcasts"), LivePrReviews = M("LivePrReviews"), LivePrGuestPosts = M("LivePrGuestPosts");
const LivePrJournalist = dynamic(() => import("./live-more").then((m) => m.LivePrJournalist as I), { loading: () => <ViewSkeleton /> });
const LivePrPitch = dynamic(() => import("./live-more").then((m) => m.LivePrPitch as I), { loading: () => <ViewSkeleton /> });
const Card = dynamic(() => import("./live").then((m) => m.PrCard as P), { loading: () => null });

/** The kinds this file answers for a real company (live-gate.tsx READY.pr lists the same). */
export const LIVE_PR_KINDS = ["ideas", "journalists", "journalist", "pitch", "pitches", "coverage", "podcasts", "reviews", "guest", "guestdoc", "setup"];

/** Saved ids are the server's (pitch_…, jr_… or uuids); a demo variant ("writing", "j1") isn't one. */
const savedId = (v: string) => (v && !/^(j\d+|writing|sent|empty|loading|failed|huge|readonly|waiting|noai|ai|blocked|lists|thin|new)$/.test(v) ? v : "");

/** The chat's card for a first job, from the company's own PR. */
export const livePrCard = (job: string): ReactNode => <Card job={job} />;
/** The header views' live bodies (views.tsx). */
export const livePrView = (id: "ideas" | "journalists" | "pitches" | "coverage"): ReactNode =>
  id === "ideas" ? <LivePrIdeas /> : id === "journalists" ? <LivePrJournalists /> : id === "pitches" ? <LivePrPitches /> : <LivePrCoverage />;

/** The real-company panel for a PR id, or null (the demo's). */
export function livePrArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", a = ""] = id.split(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: ReactNode, wide = true, bleed = false): FrameArtifact => ({ id, label, icon, content, wide, bleed });
  const saved = savedId(a);
  switch (kind) {
    case "ideas": return art(t("Story ideas"), RiNewspaperLine, <LivePrIdeas />);
    case "mentions": return art(t("Earn mentions"), RiMailSendLine, <LiveMentions key={id} domain={a || undefined} />);
    case "journalists": return art(t("Journalists"), RiTeamLine, <LivePrJournalists />);
    case "journalist": return saved ? art(t("Journalist"), RiUserLine, <LivePrJournalist key={saved} id={saved} />) : art(t("Journalists"), RiTeamLine, <LivePrJournalists />);
    case "pitch": return saved ? art(t("Pitch"), RiMailSendLine, <LivePrPitch key={saved} id={saved} />) : art(t("Pitches"), RiFileList3Line, <LivePrPitches />);
    case "pitches": return art(t("Pitches"), RiFileList3Line, <LivePrPitches />);
    case "coverage": return art(t("Coverage"), RiMegaphoneLine, <LivePrCoverage />);
    case "podcasts": return art(t("Podcasts"), RiMicLine, <LivePrPodcasts />);
    case "reviews": return art(t("Reviews and lists"), RiAwardLine, <LivePrReviews />);
    case "guest": case "guestdoc": return art(t("Guest posts"), RiArticleLine, <LivePrGuestPosts />);
    case "setup": return art(t("PR settings"), RiSettings3Line, <LivePrSettings />, false);
    default: return null;
  }
}
