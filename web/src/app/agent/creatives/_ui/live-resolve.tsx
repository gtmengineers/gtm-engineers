"use client";
import { t } from "@/lib/i18n";

// A real company's own versions of Creatives' panels, by id. Used by spec.tsx's resolve and the
// header views before the demo's; the demo never reaches these (they answer only for a signed-in company). Lazy
// imports keep the live panels out of the spec → patterns import chain. Kinds answered here are on live-gate's
// READY.creatives list. A demo variant in an id ("make:pictures", "editor:hook") opens the kind's own live panel.
import { RiBookmarkLine, RiCheckboxMultipleLine, RiFilmLine, RiImageLine, RiMovieLine, RiPaletteLine, RiSlideshowLine, RiUserVoiceLine, RiVideoLine, RiWallet3Line } from "@remixicon/react";
import dynamic from "next/dynamic";
import type { ComponentType, ReactNode } from "react";
import { ViewSkeleton, type FrameArtifact } from "@/components/agent-ui/kit";
import { liveCompany } from "@/components/agent-frame/frame-api";

type P = ComponentType<Record<string, unknown>>;
const L = (n: "LiveMake" | "LiveAdMaker" | "LiveMade" | "LiveApproved" | "LiveStyles" | "LivePays" | "OpenInLinkedIn") => dynamic(() => import("./live").then((m) => m[n] as P), { loading: () => <ViewSkeleton /> });
const Pic = (n: "LivePictures" | "LivePicture" | "LivePictureNew" | "LivePictureLook") => dynamic(() => import("../../linkedin/_ui/live-pictures").then((m) => m[n] as P), { loading: () => <ViewSkeleton /> });
const LiveMake = L("LiveMake"), LiveAdMaker = L("LiveAdMaker"), LiveMade = L("LiveMade"), LiveApproved = L("LiveApproved"), LiveStyles = L("LiveStyles"), LivePays = L("LivePays"), OpenInLinkedIn = L("OpenInLinkedIn");
const LivePictures = Pic("LivePictures"), LivePicture = Pic("LivePicture"), LivePictureNew = Pic("LivePictureNew"), LivePictureLook = Pic("LivePictureLook");

const M = (n: "LiveFromSite" | "LiveSets" | "LiveSwipe") => dynamic(() => import("./live-more").then((m) => m[n] as P), { loading: () => <ViewSkeleton /> });
const LiveFromSite = M("LiveFromSite"), LiveSets = M("LiveSets"), LiveSwipe = M("LiveSwipe");
const LiveFill = dynamic(() => import("./live-fill").then((m) => m.LiveFill as P), { loading: () => <ViewSkeleton /> });
const VideoKinds = dynamic(() => import("./live-fill").then((m) => m.VideoKinds as P), { loading: () => <ViewSkeleton /> });
const LiveVideo = dynamic(() => import("./live-video").then((m) => m.LiveVideo as P), { loading: () => <ViewSkeleton /> });
const LivePresenter = dynamic(() => import("./live-presenter").then((m) => m.LivePresenter as P), { loading: () => <ViewSkeleton /> });
/** A video's own id (12 hex characters), as against a demo variant ("webinar:empty", "editor:hook"). */
const job = (a: string) => (/^[0-9a-f]{12}$/.test(a) ? a : undefined);

/** The panel kinds this file answers for a real company (live-gate.tsx READY.creatives lists the same, plus "adlib"). */
export const LIVE_CREATIVES_KINDS = ["make", "variants", "approved", "infographic", "pictures", "picture", "picture-new", "picture-look", "styles", "presenter", "editor", "video", "webinar", "recreate", "swipe", "pays", "post"];

/** The header views' live bodies (views.tsx): Make, Approved, Swipe files. */
export const liveView = (id: "make" | "approved" | "swipe-files"): ReactNode => (id === "make" ? <LiveMake /> : id === "approved" ? <LiveApproved /> : <LiveSwipe />);

/** The real-company panel for a Creatives id, or null (the demo's, or a kind this doesn't cover). */
export function liveCreativesArtifact(id: string): FrameArtifact | null {
  if (!liveCompany()) return null;
  const [kind = "", a = "", b = "", ...rest] = id.split(":");
  const art = (label: string, icon: FrameArtifact["icon"], content: ReactNode, wide = true, bleed = false): FrameArtifact => ({ id, label, icon, content, wide, bleed });
  switch (kind) {
    case "make":
      // From a chat: make:fill:<draft>[:<maker>] · make:new:<maker> · make:video[:<draft>] (the kinds of video).
      if (a === "fill" || a === "new") return art(t("Make"), RiImageLine, <LiveFill key={id} draft={a === "fill" ? b || undefined : undefined} maker={a === "fill" ? rest[0] : b || undefined} />);
      if (a === "video") return art(t("Short video"), RiMovieLine, <VideoKinds key={id} fill={b || undefined} />);
      // make:words · make:library:<ad id> (Make one like this) · make:edit:<made id> (Edit words) · make:site · make:set.
      if (a === "words" || a === "library" || a === "edit") return art(t("Make an ad"), RiImageLine, <LiveAdMaker key={id} refId={a === "library" ? b || undefined : undefined} from={a === "edit" ? b : undefined} />);
      // make:site · make:site:<research id> (one research pass) · make:set · make:set:<idea> (from a swipe file).
      if (a === "site" || a === "research" || a === "ideas") return art(b ? t("Research") : t("Ad from your website"), RiImageLine, <LiveFromSite key={id} id={b || undefined} />);
      if (a === "set") return art(t("Every size"), RiImageLine, <LiveSets key={id} idea={b ? (() => { try { return decodeURIComponent([b, ...rest].join(":")); } catch { return b; } })() : undefined} />);
      return art(t("Make"), RiImageLine, <LiveMake />);
    case "variants": return a ? art(t("Creative"), RiCheckboxMultipleLine, <LiveMade key={id} id={[a, b, ...rest].filter(Boolean).join(":")} />) : art(t("Make"), RiImageLine, <LiveMake />);
    case "approved": return art(t("Approved"), RiCheckboxMultipleLine, <LiveApproved />);
    case "infographic": case "pictures": return art(t("Pictures"), RiSlideshowLine, <LivePictures />);
    case "picture": return a ? art(t("Picture"), RiImageLine, <LivePicture key={id} id={a} />) : art(t("Pictures"), RiSlideshowLine, <LivePictures />);
    // picture-new:<post>:<kind>:<look> (look = "brand:<id>", from Our styles › Use).
    case "picture-new": return art(t("Make a picture"), RiImageLine, <LivePictureNew key={id} post={a || undefined} kind={b === "carousel" ? "carousel" : undefined} look={rest.join(":") || undefined} />);
    case "picture-look": return art(t("New style"), RiPaletteLine, <LivePictureLook />, false);
    case "styles": return art(t("Our styles"), RiPaletteLine, <LiveStyles />);
    case "presenter": return art(t("Presenter video"), RiUserVoiceLine, <LivePresenter />);
    // Video: the customer's own Claude Code or Codex makes it on this computer. video:<id> · webinar:<id> · recreate:<id>
    // open that video; "editor" is the demo's name for the talking-head panel.
    case "editor": return art(t("Talking-head video"), RiMovieLine, <LiveVideo kind="talk" />);
    case "video": return art(t("Talking-head video"), RiMovieLine, <LiveVideo key={id} kind="talk" id={job(a)} />);
    case "webinar": return art(t("Webinar clips"), RiVideoLine, <LiveVideo key={id} kind="webinar" id={job(a)} />);
    case "recreate": return art(t("Recreate a video ad"), RiFilmLine, <LiveVideo key={id} kind="recreate" id={job(a)} />);
    case "swipe": return art(t("Swipe files"), RiBookmarkLine, <LiveSwipe key={id} />);
    case "pays": return art(t("Who pays"), RiWallet3Line, <LivePays />, false);
    case "post": return a ? art(t("Post"), RiImageLine, <OpenInLinkedIn id={a} />, false) : null;
    default: return null;
  }
}
