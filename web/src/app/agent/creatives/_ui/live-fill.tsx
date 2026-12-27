"use client";
import { msg, t, tx } from "@/lib/i18n";

// The makers, opened from a chat and filled in with what it wrote. The chat's tools (make_image, make_video,
// open_maker) keep the words as a brief (a draft with a `fill`) and link here: make:fill:<draft id>[:<maker>]. A maker
// with nothing from a chat opens as make:new:<maker>; the kinds of short video as make:video[:<draft id>].
import { RiFilmLine, RiImageLine, RiMovieLine, RiUserVoiceLine, type RemixiconComponentType } from "@remixicon/react";
import { useFrame } from "@/components/agent-ui/kit";
import { cx } from "@/components/agent-ui/utils/cx";
import { useView } from "@/lib/data/hooks";
import type { MakerFill } from "@/contracts/frame";
import { LoadFailed, Skeleton } from "@/components/agent-frame/ui";
import { PanelTitle } from "../../linkedin/_shared/panels";
import { Line } from "../../linkedin/_shared/cards";
import { LiveAdMaker } from "./live";
import { LivePresenter } from "./live-presenter";
import { LiveVideo } from "./live-video";
import { LivePictureNew } from "../../linkedin/_ui/live-pictures";

type Maker = MakerFill["maker"];
const MAKERS: Maker[] = ["ad", "video_ad", "cartoon", "slide", "social", "carousel", "demo", "explainer", "talking_head", "video"];
const asMaker = (m?: string): Maker | undefined => (MAKERS as string[]).includes(m ?? "") ? (m as Maker) : undefined;
const empty = (maker: Maker): MakerFill => ({ maker, kind: maker === "video_ad" || maker === "explainer" ? "video" : "image", about: "", headline: "", button: "", size: "li-1x1", versions: maker === "video_ad" || maker === "explainer" ? 1 : 2, motion: "", script: "" });

/** The kinds of short video (the owner's list): each opens its own maker, filled in from the chat when there is one. */
const KINDS: { maker: Maker; label: string; line: string; icon: RemixiconComponentType }[] = [ // data-ok: the product's kinds of video
  { maker: "video_ad", label: msg("An ad with motion graphics"), line: msg("No footage needed: your words on a moving picture · 6-second clips"), icon: RiFilmLine },
  { maker: "demo", label: msg("A product demo"), line: msg("A presenter walks through it from your script"), icon: RiUserVoiceLine },
  { maker: "explainer", label: msg("An explainer"), line: msg("An illustrated scene that moves · 6-second clips"), icon: RiImageLine },
  { maker: "talking_head", label: msg("A talking head from your recording"), line: msg("Upload your clip; it's cut and captioned"), icon: RiMovieLine },
];

/** "What kind of video?": four ways, each its own maker. */
export function VideoKinds({ fill }: { fill?: string }) {
  const { openArtifact } = useFrame();
  return (
    <div className="flex flex-col gap-4">
      <PanelTitle title={t("Short video")} sub={t("What kind of video?")} />
      <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
        {/* The 15-second video ad (3 scenes, made and joined): the chat writes the scenes, then its card asks first. */}
        <button type="button" onClick={() => window.dispatchEvent(new CustomEvent("media:ask", { detail: t("Make a 15-second video ad") }))}
          className={cx("flex min-w-0 cursor-pointer items-start gap-3 rounded-2xl bg-background-primary-default p-3 text-start shadow-xs ring-1 ring-separator-border hover:shadow-md")}>
          <RiFilmLine className="mt-0.5 size-5 shrink-0 text-foreground-icon-secondary" aria-hidden />
          <span className="flex min-w-0 flex-col gap-1"><span className="text-body-medium text-text-primary">{t("A 15-second video ad")}</span><span className="text-body-2-regular text-text-tertiary">{t("3 scenes of 5 seconds, made and joined · written in the chat")}</span></span>
        </button>
        {KINDS.map((k) => { const I = k.icon; return (
          <button key={k.maker} type="button" onClick={() => openArtifact(fill ? `make:fill:${fill}:${k.maker}` : `make:new:${k.maker}`)}
            className={cx("flex min-w-0 cursor-pointer items-start gap-3 rounded-2xl bg-background-primary-default p-3 text-start shadow-xs ring-1 ring-separator-border hover:shadow-md")}>
            <I className="mt-0.5 size-5 shrink-0 text-foreground-icon-secondary" aria-hidden />
            <span className="flex min-w-0 flex-col gap-1"><span className="text-body-medium text-text-primary">{tx(k.label)}</span><span className="text-body-2-regular text-text-tertiary">{tx(k.line)}</span></span>
          </button>); })}
      </div>
    </div>
  );
}

/** One maker with a fill (from a chat's brief, or empty). */
function Maker({ f, draft }: { f: MakerFill; draft?: string }) {
  switch (f.maker) {
    case "video": return <VideoKinds fill={draft} />;
    case "carousel": return <LivePictureNew kind="carousel" text={[f.headline, f.about].filter(Boolean).join("\n\n") || undefined} />;
    case "demo": return <LivePresenter script={f.script || f.about || undefined} />;
    case "talking_head": return <LiveVideo kind="talk" note={f.about || undefined} />;
    case "video_ad": case "explainer": return <LiveAdMaker fill={{ ...f, kind: "video" }} />;
    default: return <LiveAdMaker fill={{ ...f, kind: "image" }} />;
  }
}

/** make:fill:<draft>[:<maker>] (a chat's brief), or make:new:<maker> (nothing from a chat). */
export function LiveFill({ draft, maker }: { draft?: string; maker?: string }) {
  const want = asMaker(maker);
  const v = useView("chief.drafts", draft ? { id: draft } : undefined);
  if (!draft) return <Maker f={empty(want ?? "ad")} />;
  const rows = v.data?.rows;
  if (v.error && !rows) return <LoadFailed what={t("what the chat wrote")} onRetry={v.refetch} />;
  if (!rows) return <Skeleton rows={4} />;
  const f = rows[0]?.fill;
  if (!f) return <div className="flex flex-col gap-3"><Line>{t("That brief is gone. Start from the maker instead.")}</Line><Maker f={empty(want ?? "ad")} /></div>;
  return <Maker key={`${draft}:${want ?? f.maker}`} f={{ ...f, maker: want ?? asMaker(f.maker) ?? f.maker }} draft={draft} />;
}
