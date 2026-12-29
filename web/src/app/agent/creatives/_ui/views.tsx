"use client";
import { t, msg, tn } from "@/lib/i18n";

// Creatives' header-menu views: Make, Ad library, Approved, Swipe files.
// Pictures stay picture grids. Each view: one quiet line of facts worked out from what's shown, one primary action,
// the rest quiet; the gallery below drops its own title (the pill names the view).
import { RiBookmarkLine, RiCheckboxMultipleLine, RiImageAddLine, RiLayoutMasonryLine } from "@remixicon/react";
import type { ReactNode } from "react";
import { addViews, goView, peekView, useFrame, useView, ViewFocus, ViewSkeleton, type Intent } from "@/components/agent-ui/kit";
import { Quiet } from "@/components/agent-search/ui";
import { goTo, runFlow } from "../../linkedin/_shared/patterns";
import { AdLibrary, ApprovedView, SwipeView } from "./galleries";
import { InView, MakeAds, STARTS } from "./make";
import { liveCompany } from "@/components/agent-frame/frame-api";
import { liveView } from "./live-resolve";
import { gtmNow } from "@/lib/gtm";

const K = "creatives";
const btn = "flex h-9 cursor-pointer items-center gap-1.5 rounded-full px-3.5 text-body-medium max-lg:h-11 bg-linear-to-b from-accent-500 to-accent-600 text-white";
const plural = (k: number, one: string, many = `${one}s`) => `${k.toLocaleString("en-US")} ${k === 1 ? one : many}`;
const Page = ({ children }: { children: ReactNode }) => <InView.Provider value><div className="@container flex flex-col">{children}</div></InView.Provider>;

function MakeFocus() {
  const s = useView("creatives.maker").data?.summary;
  return <Page>
    {s ? <ViewFocus facts={[t("{value1} ways to start", { value1: STARTS.length }), t("pictures {value1} each", { value1: s.picPrice }), t("your main style is picked"), t("{value1} so far in {value2} sizes", { value1: tn(s.approved, "{count} approved ad", "{count} approved ads"), value2: s.approvedSizes })]} /> : <ViewSkeleton rows={1} />}
    <MakeAds />
  </Page>;
}

function LibraryFocus() {
  return liveCompany() ? <Page><AdLibrary /></Page> : <DemoLibraryFocus />;
}
function DemoLibraryFocus() {
  const s = useView("creatives.library", { group: t("All"), stage: "All", proven: false }).data?.summary;
  if (!s) return <ViewSkeleton />;
  return <Page>
    <ViewFocus facts={[t("{value1} from {value2} B2B companies", { value1: tn(s.total, "{count} LinkedIn ad", "{count} LinkedIn ads"), value2: s.companies }), `${tn(s.consideration, "{count} consideration ad", "{count} consideration ads")}`, t("{value1} of the {value2} shown are proven", { value1: s.proven, value2: s.shown }), t("open any ad, then Make one like this")]}
      actions={<><button type="button" className={btn} onClick={() => goView(K, "make")}>{t("Make an ad")}</button><Quiet onClick={goTo("flows:tool:creatives.adlib")}>{t("Search by company")}</Quiet></>} />
    <AdLibrary />
  </Page>;
}

/** Library › Creatives › Approved creatives: the same picture grid as the Creatives agent, never a table. */
export const approvedLibraryView = () => (liveCompany() ? liveView("approved") : <ApprovedView />);

function ApprovedFocus() {
  const s = useView("creatives.approved").data?.summary;
  if (!s) return <ViewSkeleton />;
  return <Page>
    <ViewFocus facts={[tn(s.total, "{count} approved creative", "{count} approved creatives"), t("{value1} pictures, {value2} videos", { value1: s.pictures, value2: s.videos }), t("running in {value1} places", { value1: s.places }), t("latest {value1}", { value1: s.latest })]}
      actions={<><button type="button" className={btn}>{t("Download all")}</button><Quiet onClick={() => goView(K, "make")}>{t("Make more")}</Quiet><Quiet onClick={goTo("flows:tool:creatives.resize")}>{t("Resize to every size")}</Quiet></>} />
    <ApprovedView />
  </Page>;
}

function SwipeFocus() {
  const { openArtifact } = useFrame();
  const s = useView("creatives.swipes").data?.summary;
  if (!s) return <ViewSkeleton />;
  return <Page>
    <ViewFocus facts={[tn(s.total, "{count} save", "{count} saves"), t("{value1} boards", { value1: s.boards }), t("from {value1} places", { value1: s.sources })]}
      actions={<><button type="button" className={btn} onClick={runFlow(K, "ads")}>{t("Make ads like these")}</button><Quiet onClick={() => openArtifact("adlib", { expand: true })}>{t("Save from the ad library")}</Quiet></>} />
    <SwipeView />
  </Page>;
}

addViews(K, [
  { id: "make", label: msg("Make"), open: "make", contract: "creatives.maker", icon: RiImageAddLine, placeholder: msg("Ask about making an ad…"), render: () => (liveCompany() ? liveView("make") : <MakeFocus />) },
  { id: "ad-library", label: msg("Ad library"), open: "adlib", contract: "creatives.library", icon: RiLayoutMasonryLine, count: () => peekView("creatives.library", { group: t("All"), stage: "All", proven: false })?.summary.total.toLocaleString("en-US"), placeholder: msg("Ask about the ad library…"), render: () => <LibraryFocus /> },
  { id: "approved", label: msg("Approved"), open: "approved", contract: "creatives.approved", icon: RiCheckboxMultipleLine, count: () => (liveCompany() ? (gtmNow().creatives.made ?? []).filter((m) => m.state === "approved").length || undefined : peekView("creatives.approved")?.summary.total), placeholder: msg("Ask about approved creatives…"), render: () => (liveCompany() ? liveView("approved") : <ApprovedFocus />) },
  { id: "swipe-files", label: msg("Swipe files"), open: "swipe", contract: "creatives.swipes", icon: RiBookmarkLine, count: () => (liveCompany() ? undefined : peekView("creatives.swipes")?.summary.total), placeholder: msg("Ask about your swipe files…"), render: () => (liveCompany() ? liveView("swipe-files") : <SwipeFocus />) },
]);

/** Typed asks that open each view (the flows that open the same thing drop these words, so the view wins). */
export const CREATIVES_VIEW_INTENTS: Intent[] = [ // data-ok: typed-ask config (phrases), not data
  { id: `${K}:view:make`, label: msg("Make"), agent: K, sub: msg("Creatives › Make"), phrases: ["make an ad", "make ads", "new ad", "make"], go: () => goView(K, "make") },
  { id: `${K}:view:ad-library`, label: msg("Ad library"), agent: K, sub: msg("Creatives › Ad library"), phrases: ["ad library", "the ad library", "ad ideas", "show the ad library"], go: () => goView(K, "ad-library") },
  { id: `${K}:view:approved`, label: msg("Approved"), agent: K, sub: msg("Creatives › Approved"), phrases: ["approved", "approved creatives", "approved ads", "show approved"], go: () => goView(K, "approved") },
  { id: `${K}:view:swipe-files`, label: msg("Swipe files"), agent: K, sub: msg("Creatives › Swipe files"), phrases: ["swipe files", "swipe file", "my saves", "saved ads"], go: () => goView(K, "swipe-files") },
];

const norm = (t: string) => t.toLowerCase().trim().replace(/[?.!]+$/, "").replace(/^(show|open|see|go to)( me)? /, "").replace(/^(the|my) /, "").trim();
/** A typed ask that names one of these views exactly ("journalists", "show the pitches"): checked before the chat's own words. */
export const viewAskOf = (list: Intent[]) => (t: string) => { const x = norm(t); return list.find((i) => i.label.toLowerCase() === x || i.phrases.includes(x)); };
export const viewAsk = viewAskOf(CREATIVES_VIEW_INTENTS);
