"use client";
import { t, msg } from "@/lib/i18n";

// A real company's own versions of ABM's panels, by id. Used by app.tsx's resolver and the header
// views (views.tsx) before the demo's; the demo never reaches these (they answer only for a signed-in company). Lazy
// imports keep the live panels (and the old ABM store) out of the views → patterns import chain. Kinds answered here
// are on live-gate's READY.abm list. A demo variant in an id ("account:brightwell", "lp:live") opens the company's own
// item when it has one by that id, else the kind's index.
import { LandingNew, LandingPage, LandingPages } from "@/components/agent-frame/landing";
import {
  RiAdvertisementLine, RiBarChartBoxLine, RiBuilding2Line, RiCalendarCheckLine, RiFileTextLine, RiGlobalLine, RiGroupLine, RiLayoutLine,
  RiHistoryLine, RiListCheck3, RiMailLine, RiPlugLine, RiPulseLine, RiRoadMapLine, RiSettings4Line, RiSlideshowLine, RiTableLine, RiUserLine} from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType, ReactNode } from "react";
import { EmptyState, ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";

type P = ComponentType<Record<string, unknown>>;
type N = "LiveAccounts" | "LiveAccount" | "LiveBrief" | "LivePeople" | "LiveGroup" | "LivePerson" | "LiveSignals" | "LiveChanges" | "LivePlays" | "LivePlay" | "LiveHandoffs" | "LiveEmails"
  | "LiveGifts" | "LiveMonday" | "LiveResults" | "LivePlan" | "LiveAds" | "LiveAdsByAccount" | "LiveLandingPages" | "LiveWork" | "LiveTargetAccounts";
const L = (n: N) => dynamic(() => import("./live-abm").then((m) => m[n] as P), { loading: () => <ViewSkeleton /> });
const LiveAccounts = L(msg("LiveAccounts")), LiveAccount = L(msg("LiveAccount")), LiveBrief = L(msg("LiveBrief")), LivePeople = L(msg("LivePeople")), LiveGroup = L(msg("LiveGroup")), LivePerson = L(msg("LivePerson"));
const LiveSignals = L(msg("LiveSignals")), LiveChanges = L(msg("LiveChanges")), LivePlays = L(msg("LivePlays")), LivePlay = L(msg("LivePlay")), LiveHandoffs = L(msg("LiveHandoffs")), LiveEmails = L(msg("LiveEmails"));
const LiveMonday = L(msg("LiveMonday")), LiveResults = L(msg("LiveResults")), LivePlan = L(msg("LivePlan")), LiveAds = L(msg("LiveAds")), LiveAdsByAccount = L(msg("LiveAdsByAccount"));
const LiveWork = L(msg("LiveWork")), LiveTargetAccounts = L(msg("LiveTargetAccounts"));
const LivePlaySteps = dynamic(() => import("./live-plays").then((m) => m.LivePlaySteps as P), { loading: () => <ViewSkeleton /> });
const LivePlanAccounts = dynamic(() => import("./live-plays").then((m) => m.LivePlanAccounts as P), { loading: () => <ViewSkeleton /> });
const LiveAbmSettings = dynamic(() => import("./live-settings").then((m) => m.LiveAbmSettings as P), { loading: () => <ViewSkeleton /> });
const LiveAbmConnections = dynamic(() => import("./live-settings").then((m) => m.LiveAbmConnections as P), { loading: () => <ViewSkeleton /> });
const LiveAdMaker = dynamic(() => import("./live-ads").then((m) => m.LiveAdMaker as P), { loading: () => <ViewSkeleton /> });
const LiveCampaign = dynamic(() => import("./live-ads").then((m) => m.LiveCampaign as P), { loading: () => <ViewSkeleton /> });
const LiveAbmSetup = dynamic(() => import("./live-setup").then((m) => m.LiveAbmSetup as P), { loading: () => <ViewSkeleton /> });

/** Every ABM panel is native: plays,
 *  plan and settings, connections and ads are in live-plays.tsx, live-settings.tsx and live-ads.tsx. */
const SETTINGS_TABS = ["plan", "stages", "handoff", "limits", "team"];
const safe = (x?: string) => (x && /^[\w-]{2,80}$/.test(x) ? x : "");

/** The panel kinds this file answers for a real company (live-gate.tsx READY.abm lists the same). */
export const LIVE_ABM_KINDS = ["accounts", "account", "brief", "compare", "people", "bg", "bg-large", "group", "person", "signals", "visits", "changes", "plays", "play", "playpage", "play-edit", "first-run",
  "handoff", "emails", "monday", "results", "plan", "goal", "icp", "icp-bench", "scoring", "candidates", "repick", "mapping", "setup", "ads", "ads-by-account", "admaker", "ad",
  "lp", "lp-list", "lp-pick", "lp-editor", "abm-settings", "abm-connections", "work", "notify", "history", "sample"];

/** The header views' live bodies (views.tsx): Accounts, Buying groups, Plays, Results. */
export const liveAbmView = (id: "accounts" | "buying-groups" | "plays" | "results"): ReactNode | null =>
  !liveCompany() ? null : id === "accounts" ? <LiveAccounts /> : id === "buying-groups" ? <LivePeople /> : id === "plays" ? <LivePlays /> : <LiveResults />;

/** The real-company panel for an ABM id, or null (the demo's, or a kind this doesn't cover). */
export function liveAbmArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", a = "", b = ""] = id.split(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: ReactNode, wide = true, bleed = false): FrameArtifact => ({ id, label, icon, content, wide, bleed });
  switch (kind) {
    case "accounts": return a === "handoffs" ? art(t("Hand-offs"), RiMailLine, <LiveHandoffs />) : art(t("Accounts"), RiTableLine, <LiveAccounts />);
    case "compare": return art(t("Accounts"), RiTableLine, <LiveAccounts />);
    case "account": return a ? art(t("Account"), RiBuilding2Line, <LiveAccount key={id} id={a} />) : art(t("Accounts"), RiTableLine, <LiveAccounts />);
    case "brief": return art(t("Account brief"), RiFileTextLine, <LiveBrief key={id} id={b || a} />);
    case "people": case "bg-large": return art(t("Buying groups"), RiGroupLine, <LivePeople />);
    case "bg": case "group": return a ? art(t("Buying group"), RiGroupLine, <LiveGroup key={id} id={a} />) : art(t("Buying groups"), RiGroupLine, <LivePeople />);
    case "person": return art(t("Person"), RiUserLine, <LivePerson key={id} id={a} />, false);
    case "signals": return art(t("Signals"), RiPulseLine, <LiveSignals key={id} />);
    case "visits": return art(t("Website visits"), RiGlobalLine, <LiveSignals key={id} web />);
    case "changes": return art(t("Stage changes"), RiPulseLine, <LiveChanges />);
    case "plays": case "first-run": return art(t("Plays"), RiSlideshowLine, <LivePlays />);
    case "play": case "playpage": return a ? art(t("Play"), RiSlideshowLine, <LivePlay key={id} id={a} />) : art(t("Plays"), RiSlideshowLine, <LivePlays />);
    case "play-edit": return safe(a) ? art(t("Play steps"), RiSlideshowLine, <LivePlaySteps key={id} id={safe(a)} />) : art(t("Plays"), RiSlideshowLine, <LivePlays />);
    case "handoff": return art(t("Hand-offs"), RiMailLine, <LiveHandoffs />);
    case "emails": return art(t("Drafts for review"), RiMailLine, <LiveEmails />);
    // Gifts & mail are not in the new version.
    case "monday": return art(t("Monday review"), RiCalendarCheckLine, <LiveMonday />);
    case "results": return art(t("Results"), RiBarChartBoxLine, <LiveResults />);
    case "plan": case "goal": return art(t("Plan"), RiRoadMapLine, <LivePlan />, false);
    case "icp": case "icp-bench": return art(t("Plan and sign-off"), RiUserLine, <LiveAbmSettings key={id} tab="plan" tabs={false} />, false);
    case "scoring": return art(t("Journey stages"), RiBarChartBoxLine, <LiveAbmSettings key={id} tab="stages" tabs={false} />, false);
    case "abm-settings": return art(t("ABM settings"), RiSettings4Line, <LiveAbmSettings key={id} tab={SETTINGS_TABS.includes(a) ? a : "plan"} />, false);
    case "abm-connections": return art(t("ABM connections"), RiPlugLine, <LiveAbmConnections />, false);
    case "candidates": case "repick": return art(t("Plan your accounts"), RiTableLine, <LivePlanAccounts />);
    // "sample" (the demo's sample plan) opens the company's own set-up: a real company never sees the made-up one.
    // Set-up is a native panel in LinkedIn's set-up pattern, no longer the old page whole.
    case "setup": case "mapping": case "sample": return art(t("Set up ABM"), RiBuilding2Line, <LiveAbmSetup />, false);
    case "ads": return art(t("Ads"), RiAdvertisementLine, <LiveAds />);
    case "ads-by-account": return art(t("Ads by account"), RiAdvertisementLine, <LiveAdsByAccount />);
    case "admaker": return art(t("Ad maker"), RiAdvertisementLine, <LiveAdMaker />);
    case "ad": return safe(a) ? art(a === "new" ? t("New campaign") : t("Campaign"), RiAdvertisementLine, <LiveCampaign key={id} id={safe(a)} />) : art(t("Ads"), RiAdvertisementLine, <LiveAds />);
    case "lp-list": return art(t("Landing pages"), RiLayoutLine, <LandingPages />);
    case "lp-pick": return art(t("New landing page"), RiLayoutLine, <LandingNew />);
    // lp:<page id> / lp-editor:<page id>: the page canvas; editing and preview here, Publish asks there.
    case "lp": case "lp-editor": return /^lp_[\w-]{4,40}$/.test(a) ? art(t("Landing page"), RiLayoutLine, <LandingPage id={a} />, true, true) : art(t("Landing pages"), RiLayoutLine, <LandingPages />);
    // Work and notifications: what needs you and what's running, from the company's ABM (never the demo's rows).
    case "work": case "notify": return art(kind === "notify" ? t("Needs you") : t("Work"), RiListCheck3, <LiveWork key={id} />, false);
    // ABM's chats aren't kept as threads yet: nothing to list (the demo's threads never show).
    case "history": return art(t("History"), RiHistoryLine, <EmptyState icon={RiHistoryLine} title={t("No past chats yet")} hint={t("Each job's chat will be listed here.")} />, false);
    // Target accounts from any chat: ABM's own set-up or account planning (one list, the one ABM and its worker read).
    case "run": return a === "abm.accounts" ? art(t("Target accounts"), RiTableLine, <LiveTargetAccounts />, true, true) : null;
    default: return null;
  }
}
