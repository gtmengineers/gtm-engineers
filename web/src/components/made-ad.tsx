"use client";
// A picture or clip made by the image model (Make an ad, live creative sets): one card that opens its creative page.
import Link from "next/link";
import { fileSrc } from "@/lib/ad-library";
import type { MadeAd } from "@/lib/gtm";
import { MADE_RATIO, madeChannel, madeSizeName } from "@/lib/made-ad";
export { MADE_RATIO, madeChannel, madeSizeName };

/** Width ÷ height of each made size. */
/** Where a made size runs. */
/** A size in marketer words; the ratio is on hover. */

export function MadeCard({ m, sub }: { m: MadeAd; sub?: string }) {
  return (
    <Link className="ccard" href={`/creatives/library/${encodeURIComponent(m.id)}`} title={m.brief}>
      <span className="tileart" style={{ aspectRatio: String(MADE_RATIO[m.size] ?? 1), background: "var(--n50)" }}>
        {m.video ? <video src={fileSrc(m.video)} poster={fileSrc(m.key)} muted loop playsInline style={{ width: "100%", height: "100%", objectFit: "contain" }} onMouseEnter={(e) => void e.currentTarget.play()} onMouseLeave={(e) => e.currentTarget.pause()} />
          : /* eslint-disable-next-line @next/next/no-img-element */ <img src={fileSrc(m.key)} alt={m.headline} style={{ width: "100%", height: "100%", objectFit: "contain" }} />}
      </span>
      <div className="col" style={{ gap: 2, minWidth: 0 }}><span className="small tiletitle">{m.headline}</span>
        <span className="tiny dim">{sub ?? `${m.kind === "video" ? "Video · 6 s" : madeSizeName(m.size)} · ${madeChannel(m.size)}`}{m.state === "approved" ? " · Approved" : ""}</span></div>
    </Link>
  );
}
