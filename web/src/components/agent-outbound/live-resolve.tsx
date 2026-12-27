"use client";
import { t } from "@/lib/i18n";
// A real company's own versions of Outbound's panels, by id: the old screens' routes in the new
// look (live-lists.tsx, live-records.tsx, live-send.tsx). Used by app.tsx's resolver before the demo's views; the demo
// never reaches these: they answer only for a signed-in company. Kinds answered here are the ones on live-gate's READY
// list for outbound. A demo variant in an id ("list:carriers", "record:person") opens the kind's index, never the demo.
import { Skeleton } from "@/components/agent-frame/ui";
import { RiBuilding2Line, RiGroupLine, RiUserForbidLine, RiBarChartBoxLine, RiCalendarLine, RiChatSmile2Line, RiDatabase2Line, RiFileTextLine, RiFolder3Line, RiMailSendLine, RiPlayList2Line, RiPulseLine, RiSearchLine, RiSparkling2Line, RiStackLine, RiTableLine, RiUploadCloud2Line, RiUser3Line } from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType, ReactNode } from "react";
import { type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { isId } from "./live-bits";

type P = ComponentType<Record<string, unknown>>;
const lists = (n: "LiveLists" | "LiveTable" | "LiveImport" | "LiveFind") => dynamic(() => import("./live-lists").then((m) => m[n] as P), { loading: () => <Skeleton rows={4} /> });
const recs = (n: "LiveRecords" | "LiveRecord" | "LivePlays" | "LivePlay" | "LiveSaved") => dynamic(() => import("./live-records").then((m) => m[n] as P), { loading: () => <Skeleton rows={4} /> });
const sends = (n: "LiveReview" | "LiveReplies" | "LiveSending" | "LiveMeetings" | "LiveResults") => dynamic(() => import("./live-send").then((m) => m[n] as P), { loading: () => <Skeleton rows={4} /> });
const LiveLists = lists("LiveLists"), LiveTable = lists("LiveTable"), LiveImport = lists("LiveImport"), LiveFind = lists("LiveFind");
const LiveRecords = recs("LiveRecords"), LiveRecord = recs("LiveRecord"), LivePlays = recs("LivePlays"), LivePlay = recs("LivePlay"), LiveSaved = recs("LiveSaved");
const LiveAddColumn = dynamic(() => import("./live-columns").then((m) => m.LiveAddColumn as P), { loading: () => <Skeleton rows={4} /> });
const LiveCampaign = dynamic(() => import("./live-campaign").then((m) => m.LiveCampaign as P), { loading: () => <Skeleton rows={4} /> });
const settings = (n: "LiveIcps" | "LiveNever" | "LiveOffers" | "LiveSendingPlan" | "LiveSegments") => dynamic(() => import("./live-settings").then((m) => m[n] as P), { loading: () => <Skeleton rows={4} /> });
const LiveIcps = settings("LiveIcps"), LiveNever = settings("LiveNever"), LiveOffers = settings("LiveOffers"), LiveSendingPlan = settings("LiveSendingPlan"), LiveSegments = settings("LiveSegments");
const LivePlans = dynamic(() => import("./live-plan").then((m) => m.LivePlans as P), { loading: () => <Skeleton rows={4} /> });
const LivePlan = dynamic(() => import("./live-plan").then((m) => m.LivePlan as P), { loading: () => <Skeleton rows={4} /> });
const LiveReview = sends("LiveReview"), LiveReplies = sends("LiveReplies"), LiveSending = sends("LiveSending"), LiveMeetings = sends("LiveMeetings"), LiveResults = sends("LiveResults");

/** The panel kinds this file answers for a real company (live-gate.tsx READY.outbound lists the same). */
export const LIVE_OUTBOUND_KINDS = ["lists", "list", "table", "column", "import", "find", "records", "record", "plays", "play", "camp", "campaign", "saved", "drafts", "replies", "sending", "meetings", "results", "plan", "icps", "never", "offers", "ramp", "segments"];

/** The real-company panel for an Outbound id, or null (the demo's, or a kind this doesn't cover). */
export function liveOutboundArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", a, b] = id.split(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: ReactNode, wide = true): FrameArtifact => ({ id, label, icon, content, wide, bleed: false });
  switch (kind) {
    case "lists": return art(t("Lists"), RiFolder3Line, <LiveLists />);
    case "list": case "table": return isId(a) ? art(t("List"), RiTableLine, <LiveTable key={id} id={a} />) : art(t("Lists"), RiFolder3Line, <LiveLists />);
    // column:<list id> = Add column on that list; column:<list id>:<key> = edit that column (live-columns.tsx).
    case "column": return isId(a) ? art(b ? t("Edit column") : t("Add column"), RiDatabase2Line, <LiveAddColumn key={id} id={a} edit={b} />) : art(t("Lists"), RiFolder3Line, <LiveLists />);
    case "import": return art(t("Import a list"), RiUploadCloud2Line, <LiveImport />, false);
    case "find": return art(t("Find leads"), RiSearchLine, <LiveFind />);
    case "records": return art(t("Accounts & People"), RiStackLine, <LiveRecords key={id} kind={a === "people" || a === "person" ? "person" : "company"} />);
    case "record": return isId(a) ? art(t("Record"), RiUser3Line, <LiveRecord key={id} id={a} />, false) : art(t("Accounts & People"), RiStackLine, <LiveRecords key={id} kind={a === "person" ? "person" : "company"} />);
    // Campaigns are plays here (the old app's campaigns run as plays with their own review).
    case "plays": return art(t("Plays"), RiPlayList2Line, <LivePlays key={id} adding={a === "new"} />);
    // campaign:<play id> = that play's campaign plan (live-campaign.tsx); without one, the plays to pick from.
    case "campaign": return isId(a) ? art(t("Campaign plan"), RiFileTextLine, <LiveCampaign key={id} id={a} />) : art(t("Plays"), RiPlayList2Line, <LivePlays />);
    case "play": case "camp": return isId(a) ? art(t("Play"), RiPlayList2Line, <LivePlay key={id} id={a} />) : art(t("Plays"), RiPlayList2Line, <LivePlays />);
    case "saved": return art(t("Saved AI columns"), RiSparkling2Line, <LiveSaved />);
    case "drafts": return art(t("Drafts"), RiMailSendLine, <LiveReview />);
    case "replies": return art(t("Replies"), RiChatSmile2Line, <LiveReplies />);
    case "sending": return art(t("Sending"), RiPulseLine, <LiveSending />, false);
    case "meetings": return art(t("Meetings"), RiCalendarLine, <LiveMeetings />, false);
    case "results": return art(t("Results"), RiBarChartBoxLine, <LiveResults />);
    // plan = the list plans; plan:<id> = one plan's steps (live-plan.tsx).
    case "plan": return isId(a) ? art(t("List plan"), RiFileTextLine, <LivePlan key={id} id={a} />) : art(t("List plans"), RiFileTextLine, <LivePlans />);
    // Set-up on the engine Outbound reads (live-settings.tsx), not the frame's saved set-up.
    case "icps": return art("ICPs", RiBuilding2Line, <LiveIcps />, false);
    case "never": return art(t("Never contact"), RiUserForbidLine, <LiveNever />, false);
    case "offers": return art(t("Offers & proof"), RiBuilding2Line, <LiveOffers />);
    case "ramp": return art(t("Sending plan"), RiPulseLine, <LiveSendingPlan />);
    // segments:<list id> = that list's segments.
    case "segments": return isId(a) ? art(t("Segments"), RiGroupLine, <LiveSegments key={id} tableId={a} />) : art(t("Lists"), RiFolder3Line, <LiveLists />);
    default: return null;
  }
}
