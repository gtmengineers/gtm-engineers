"use client";
// Filming guide: how to film for the reel's look. Six tiles, a label each, the detail on hover, a
// tiny 9:16 frame showing it. On the upload screen (light) and in the editor (dark, from the framing chip).
import type { ReactNode } from "react";

type Tip = { id: string; label: string; hint: string; art: ReactNode };

/** A 9:16 frame with a speaker in it: head (cx, cy, r) and shoulders below. */
function Frame({ cy = 40, r = 7, extra }: { cy?: number; r?: number; extra?: ReactNode }) {
  return (
    <svg viewBox="0 0 45 80" width="45" height="80" aria-hidden="true">
      <rect x="0.75" y="0.75" width="43.5" height="78.5" rx="5" fill="var(--fg-bg, #f3f3f5)" stroke="currentColor" strokeOpacity=".35" strokeWidth="1.5" />
      <circle cx="22.5" cy={cy} r={r} fill="currentColor" fillOpacity=".75" />
      <path d={`M${22.5 - r * 2.2} 80 Q${22.5 - r * 2.2} ${cy + r * 1.6} 22.5 ${cy + r * 1.5} Q${22.5 + r * 2.2} ${cy + r * 1.6} ${22.5 + r * 2.2} 80Z`} fill="currentColor" fillOpacity=".45" />
      {extra}
    </svg>
  );
}

const TIPS: Tip[] = [
  { id: "back", label: "Stand back", hint: "Waist up, with your room around you. The words and cards sit in that space, so you stay the main picture.", art: <Frame cy={42} r={6} /> },
  { id: "head", label: "Room above your head", hint: "About a hand's width between your head and the top of the frame. That's where words go behind your head.", art: <Frame cy={44} r={7} extra={<><path d="M8 28 H37" stroke="var(--fg-acc, #7c7cff)" strokeWidth="1.5" strokeDasharray="2 2" /><path d="M22.5 12 V26 M19.5 23 L22.5 26 L25.5 23" stroke="var(--fg-acc, #7c7cff)" strokeWidth="1.5" fill="none" strokeLinecap="round" /></>} /> },
  { id: "upright", label: "Phone upright", hint: "Film vertically (9:16), 4K if your phone can. Landscape works too if you're filmed wide.", art: <Frame cy={40} r={6} extra={<text x="22.5" y="74" textAnchor="middle" fontSize="7" fontWeight="700" fill="currentColor" fillOpacity=".7">4K</text>} /> },
  { id: "raw", label: "Just you talking", hint: "Upload the raw take: no b-roll, cutaways or captions. We add every graphic, and your face has to be on screen for that.", art: <Frame cy={40} r={6} extra={<path d="M30 8 L38 16 M38 8 L30 16" stroke="currentColor" strokeOpacity=".6" strokeWidth="1.8" strokeLinecap="round" />} /> },
  { id: "two", label: "Two setups", hint: "Optional: change position or angle halfway (sit, then stand, or move the phone). Real changes beat zooms.", art: <svg viewBox="0 0 45 80" width="45" height="80" aria-hidden="true"><g transform="translate(0 6) scale(.62)"><rect x="0.75" y="0.75" width="43.5" height="78.5" rx="5" fill="var(--fg-bg, #f3f3f5)" stroke="currentColor" strokeOpacity=".35" strokeWidth="2" /><circle cx="22.5" cy="40" r="6" fill="currentColor" fillOpacity=".75" /></g><g transform="translate(17 26) scale(.62)"><rect x="0.75" y="0.75" width="43.5" height="78.5" rx="5" fill="var(--fg-bg, #f3f3f5)" stroke="currentColor" strokeOpacity=".35" strokeWidth="2" /><circle cx="22.5" cy="36" r="10" fill="currentColor" fillOpacity=".75" /></g></svg> },
  { id: "light", label: "Light in front, quiet room", hint: "Face a window or a lamp; keep the mic or phone close. Clean sound makes the music and effects sit right.", art: <Frame cy={42} r={6} extra={<><circle cx="9" cy="12" r="4" fill="var(--fg-acc, #f5c542)" /><path d="M9 3v2M9 19v2M0 12h2M16 12h2" stroke="var(--fg-acc, #f5c542)" strokeWidth="1.3" /></>} /> },
];

export function FilmingGuide({ dark = false, only }: { dark?: boolean; only?: string[] }) {
  const tips = only ? TIPS.filter((t) => only.includes(t.id)) : TIPS;
  return (
    <div className={`fg ${dark ? "fg-dark" : ""}`} role="list" aria-label="How to film">
      {tips.map((t) => (
        <div key={t.id} className="fg-tip" role="listitem" title={t.hint} tabIndex={0}>
          {t.art}
          <b>{t.label}</b>
          <span>{t.hint}</span>
        </div>
      ))}
    </div>
  );
}
