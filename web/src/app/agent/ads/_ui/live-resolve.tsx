"use client";
import { t } from "@/lib/i18n";

// A real company's own versions of Ads' panels, by id. Used by spec.tsx's resolve, its first jobs and
// the header views before the demo's; the demo never reaches these (they answer only for a signed-in company). Lazy
// imports keep the live panels out of the spec → patterns import chain. Kinds answered here are on live-gate's READY.ads.
//   campaigns                         Google Ads campaigns read live (live.tsx)
//   campaign:<account>/<id>[/<days>]  one campaign: ad groups, keywords, search terms; read-only (live-more.tsx)
//   planner, plans, variants          the keyword plan (live-planner.tsx: Keyword Planner's flow, ads and pages per ad
//                                     group, create in Google Ads paused, never started from here)
//   accounts                          which Google Ads accounts we read (live-more.tsx)
//   meta, metaconnect                 Meta ads: media buyer, every change with Undo, what won (live-more.tsx), and the
//                                     company's own Meta key (live-onboard's MetaRow)
//   brand                             Protect my brand name: who bids on your name, a brand plan created paused (live-brand.tsx)
import { RiGoogleLine, RiKey2Line, RiMetaLine, RiShieldCheckLine } from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType, ReactNode } from "react";
import { ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";

type P = ComponentType<Record<string, unknown>>;
const MetaConnect = dynamic(() => import("@/components/agent-frame/live-onboard").then((m) => { const R = m.MetaRow; return (() => <div className="flex flex-col rounded-xl bg-background-secondary-default px-3"><R /></div>) as P; }), { loading: () => <ViewSkeleton /> });
const LiveCampaigns = dynamic(() => import("./live").then((m) => m.LiveCampaigns as P), { loading: () => <ViewSkeleton /> });
const LiveBrand = dynamic(() => import("./live-brand").then((m) => m.LiveBrand as P), { loading: () => <ViewSkeleton /> });
const LivePlanner = dynamic(() => import("./live-planner").then((m) => m.LivePlanner as P), { loading: () => <ViewSkeleton /> });
const LiveAdsAccounts = dynamic(() => import("./live-more").then((m) => m.LiveAdsAccounts as P), { loading: () => <ViewSkeleton /> });
const LiveMetaAds = dynamic(() => import("./live-more").then((m) => m.LiveMetaAds as P), { loading: () => <ViewSkeleton /> });
const LiveCampaign = dynamic(() => import("./live-more").then((m) => m.LiveCampaign as ComponentType<{ account: string; id: string; days: string }>), { loading: () => <ViewSkeleton /> });
const Card = dynamic(() => import("./live").then((m) => m.AdsCard as P), { loading: () => null });

/** The kinds this file answers for a real company (live-gate.tsx READY.ads lists the same). */
export const LIVE_ADS_KINDS = ["brand", "campaigns", "campaign", "planner", "plans", "variants", "accounts", "meta", "metaconnect"];

const planner = () => <LivePlanner />;

/** The chat's card for a first job, from the company's own ad accounts. */
export const liveAdsCard = (job: string): ReactNode => <Card job={job} />;
/** The header views' live bodies (views.tsx): Campaigns and Results read Google Ads; Keyword plan is the planner. */
export const liveAdsView = (id: "campaigns" | "keyword-plan" | "results"): ReactNode => (id === "keyword-plan" ? planner() : <LiveCampaigns />);

/** The real-company panel for an Ads id, or null (the demo's). */
export function liveAdsArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", ...rest] = id.split(":"); const a = rest.join(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: ReactNode): FrameArtifact => ({ id, label, icon, content, wide: true, bleed: false });
  switch (kind) {
    case "campaigns": return art(t("Campaigns"), RiGoogleLine, <LiveCampaigns />);
    case "brand": return art(t("Protect my brand name"), RiShieldCheckLine, <LiveBrand />);
    case "campaign": {
      // campaign:<account>/<id>/<days> from the campaigns list; a demo id ("c2", "meta1") isn't the company's.
      const [account = "", cid = "", days = "30"] = a.split("/");
      return /^\d+$/.test(account) && /^\d+$/.test(cid) ? art(t("Campaign"), RiGoogleLine, <LiveCampaign key={`${account}/${cid}`} account={account} id={cid} days={/^\d+$/.test(days) ? days : "30"} />) : art(t("Campaigns"), RiGoogleLine, <LiveCampaigns />);
    }
    case "planner": case "plans": case "variants": return art(t("Keyword plan"), RiKey2Line, planner());
    case "accounts": return art(t("Google Ads accounts"), RiGoogleLine, <LiveAdsAccounts />);
    case "meta": return art(t("Meta ads"), RiMetaLine, <LiveMetaAds />);
    case "metaconnect": return art(t("Connect Meta"), RiMetaLine, <MetaConnect />);
    default: return null;
  }
}
