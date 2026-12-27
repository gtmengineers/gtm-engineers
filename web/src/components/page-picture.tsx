"use client";
// A picture of a real web page (web/public/lp-examples). The open-source copy leaves those pictures out: they belong to
// the companies that made the pages. Then, or when one doesn't load, the page's layout is drawn instead.
import { type ImgHTMLAttributes, useState } from "react";

type Props = ImgHTMLAttributes<HTMLImageElement> & { src?: string };

export function PagePicture({ src, alt = "", className, style, ...rest }: Props) {
  const [bad, setBad] = useState("");
  if (!src || bad === src) return <DrawnPage of={src ?? ""} alt={alt} className={className} style={style} />;
  // eslint-disable-next-line @next/next/no-img-element
  return <img {...rest} src={src} alt={alt} className={className} style={style} onError={() => setBad(src)} />;
}

const bar = (x: number, y: number, w: number, h = 6, o = 0.16) => <rect key={`${x}-${y}-${w}`} x={x} y={y} width={w} height={h} rx={h / 2} fill="currentColor" opacity={o} />;

/** Three plain layouts: a form beside the words, the words in the middle over a picture, or words beside a picture. */
function DrawnPage({ of, alt, className, style }: { of: string; alt: string; className?: string; style?: React.CSSProperties }) {
  const kind = /demo|webinar|report|trial/.test(of) ? "form" : /story|one|switch/.test(of) ? "side" : "middle";
  return (
    <svg viewBox="0 0 240 320" preserveAspectRatio="xMidYMin slice" className={className} style={{ color: "#64748b", background: "#f8fafc", ...style }}
      data-drawn-page {...(alt ? { role: "img", "aria-label": alt } : { "aria-hidden": true })}>
      {bar(16, 14, 34, 7, 0.4)}{bar(128, 15, 22, 5)}{bar(156, 15, 22, 5)}<rect x="190" y="11" width="34" height="13" rx="6.5" fill="#2563eb" opacity=".75" />
      {kind === "middle" ? (
        <>
          {bar(50, 50, 140, 11, 0.5)}{bar(70, 67, 100, 11, 0.5)}{bar(60, 89, 120)}{bar(76, 100, 88)}
          <rect x="92" y="116" width="56" height="17" rx="8.5" fill="#2563eb" opacity=".8" />
          <rect x="30" y="148" width="180" height="84" rx="8" fill="currentColor" opacity=".12" />
        </>
      ) : (
        <>
          {bar(16, 52, 96, 11, 0.5)}{bar(16, 69, 78, 11, 0.5)}{bar(16, 93, 98)}{bar(16, 104, 88)}{bar(16, 115, 92)}
          <rect x="16" y="134" width="54" height="17" rx="8.5" fill="#2563eb" opacity=".8" />
          <rect x="130" y="46" width="94" height="126" rx="8" fill={kind === "form" ? "#fff" : "currentColor"} opacity={kind === "form" ? 1 : 0.12} stroke="currentColor" strokeOpacity={kind === "form" ? 0.25 : 0} />
          {kind === "form" && <>{[60, 80, 100, 120].map((y) => <rect key={y} x="140" y={y} width="74" height="13" rx="3" fill="currentColor" opacity=".12" />)}<rect x="140" y="144" width="74" height="16" rx="4" fill="#2563eb" opacity=".8" /></>}
        </>
      )}
      {[16, 88, 160].map((x) => <g key={x}><rect x={x} y="250" width="64" height="30" rx="6" fill="currentColor" opacity=".1" />{bar(x, 288, 50)}{bar(x, 299, 38, 5)}</g>)}
    </svg>
  );
}
