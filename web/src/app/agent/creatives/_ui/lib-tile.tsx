"use client";
import { t } from "@/lib/i18n";

// An ad from the ad library, drawn in code: the company's own palette (picked from its name), its initial, the words on
// the picture and the look (text only, product, photo of people, collage, logo). The originals are not stored locally.
import { RiPlayFill } from "@remixicon/react";
import { cx } from "@/components/agent-ui/utils/cx";
import type { LibAd } from "./adlib";

const INTER = "var(--font-inter), Inter, ui-sans-serif, system-ui, sans-serif";
const PAL: [string, string, string][] = [
  ["#0f172a", "#ffffff", "#38bdf8"], ["#fff7ed", "#1c1917", "#ea580c"], ["#eef2ff", "#1e1b4b", "#6366f1"], ["#052e2b", "#ecfdf5", "#34d399"],
  ["#fdf2f8", "#3b0a24", "#db2777"], ["#111111", "#fafafa", "#facc15"], ["#f0f9ff", "#0c4a6e", "#0284c7"], ["#1e1b4b", "#ffffff", "#a78bfa"],
  ["#f7fee7", "#1a2e05", "#65a30d"], ["#fef2f2", "#450a0a", "#dc2626"], ["#ffffff", "#111827", "#2563eb"], ["#3b0764", "#faf5ff", "#f0abfc"],
];
const hash = (s: string) => [...s].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
const PEOPLE = ["/lp-photos/p-emily-carter-600.webp", "/lp-photos/p-dan-brooks-600.webp", "/lp-photos/p-jennifer-walsh-600.webp", "/lp-photos/p-michael-grant-600.webp", "/lp-photos/s-team-laptops-640.webp", "/lp-photos/s-team-table-640.webp"];

export function LibTile({ ad, className, big }: { ad: LibAd; className?: string; big?: boolean }) {
  const h = hash(ad.company);
  const [bg, ink, acc] = PAL[h % PAL.length]!;
  const ratio = ad.format === "Video" ? 1.25 : ad.format === "Document" ? 1.25 : Math.min(1.25, Math.max(0.8, ad.ratio));
  const photo = ad.look === "Photo of people" || ad.look === "Talking head" ? PEOPLE[h % PEOPLE.length] : undefined;
  const words = ad.onImage && ad.onImage.length >= 18 ? ad.onImage : ad.headline;
  const cq = (v: number) => `${v}cqw`;
  return (
    <div className={cx("relative w-full overflow-hidden", className)} style={{ aspectRatio: `1 / ${ratio}`, containerType: "inline-size", background: bg, fontFamily: INTER, borderRadius: big ? 10 : 8 }}>
      {photo && (
        // eslint-disable-next-line @next/next/no-img-element
        <img src={photo} alt="" className="absolute inset-x-0 bottom-0 h-[52%] w-full object-cover" style={{ objectPosition: "center 25%" }} />
      )}
      {photo && <div className="absolute inset-x-0 bottom-0 h-[52%]" style={{ background: `linear-gradient(to bottom, ${bg} 0%, transparent 35%)` }} />}
      <div className="absolute inset-0 flex flex-col" style={{ padding: cq(7), gap: cq(3.5) }}>
        <span className="flex items-center" style={{ gap: cq(2), fontSize: cq(4.2), fontWeight: 700, color: ink }}>
          <span className="flex items-center justify-center" style={{ width: cq(7), height: cq(7), borderRadius: cq(1.8), background: acc, color: bg, fontSize: cq(4), fontWeight: 800 }}>{ad.company[0]}</span>
          {ad.company}
        </span>
        {ad.look === "Collage" && <span className="flex" style={{ gap: cq(1.6) }}>{[0, 1, 2].map((i) => <span key={i} style={{ flex: 1, height: cq(9), borderRadius: cq(1.6), background: acc, opacity: 0.25 + i * 0.25 }} />)}</span>}
        <p style={{ fontSize: cq(words.length > 70 ? 6.4 : words.length > 40 ? 7.6 : 9.4), lineHeight: 1.08, fontWeight: 780, letterSpacing: "-0.02em", color: ink }} className={photo ? "line-clamp-3" : "line-clamp-5"}>{words}</p>
        {!photo && ad.look === "Product UI" && (
          <div className="flex flex-col" style={{ marginTop: "auto", gap: cq(1.8), background: "#ffffff", borderRadius: cq(2.4), padding: cq(3), boxShadow: "0 1cqw 4cqw rgba(0,0,0,.18)" }}>
            {[70, 52, 84].map((w, i) => <span key={i} className="flex items-center" style={{ gap: cq(2) }}><span style={{ width: cq(4), height: cq(4), borderRadius: 99, background: i ? "#e5e7eb" : acc }} /><span style={{ height: cq(2.2), width: `${w}%`, borderRadius: 99, background: "#e5e7eb" }} /></span>)}
          </div>
        )}
        {!photo && ad.look === "Data / chart" && (
          <div className="flex items-end" style={{ marginTop: "auto", gap: cq(2.4), height: cq(26) }}>
            {[38, 55, 47, 72, 100].map((v, i) => <span key={i} style={{ flex: 1, height: `${v}%`, borderRadius: cq(1.2), background: acc, opacity: 0.45 + i * 0.13 }} />)}
          </div>
        )}
        {!photo && ad.look === "Illustration" && (
          <div className="relative" style={{ marginTop: "auto", height: cq(26) }}>
            <span className="absolute rounded-full" style={{ left: 0, bottom: 0, width: cq(24), height: cq(24), background: acc, opacity: 0.85 }} />
            <span className="absolute" style={{ left: cq(16), bottom: cq(4), width: cq(30), height: cq(18), borderRadius: cq(3), background: ink, opacity: 0.12 }} />
            <span className="absolute rounded-full" style={{ left: cq(42), bottom: cq(12), width: cq(10), height: cq(10), border: `${cq(1.2)} solid ${acc}` }} />
          </div>
        )}
        {!photo && !["Product UI", "Data / chart", "Illustration"].includes(ad.look) && (
          <span style={{ marginTop: "auto", display: "block", height: cq(1.4), width: cq(22), background: acc, borderRadius: 99 }} />
        )}
        {ad.cta && !photo && <span style={{ alignSelf: "flex-start", background: acc, color: bg, fontSize: cq(3.6), fontWeight: 700, padding: `${cq(1.6)} ${cq(3.2)}`, borderRadius: 99 }}>{ad.cta}</span>}
      </div>
      {ad.format === "Video" && <span className="absolute flex items-center justify-center rounded-full bg-black/55 text-white" style={{ right: cq(5), bottom: cq(5), width: cq(12), height: cq(12) }}><RiPlayFill style={{ width: cq(6), height: cq(6) }} aria-label={t("Video")} /></span>}
      {ad.format === "Document" && <span className="absolute rounded bg-black/55 text-white" style={{ right: cq(5), bottom: cq(5), fontSize: cq(3.4), padding: `${cq(0.8)} ${cq(2)}` }}>{t("PDF · 8 pages")}</span>}
    </div>
  );
}
