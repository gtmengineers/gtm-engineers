// Platform safe zones. Instagram Reels, TikTok and LinkedIn draw their own buttons and text over a 1080×1920
// video. Confidence per platform below.
//   Meta Reels ads: keep the top 14 %, bottom 35 % (content y ≤ 1248) and 6 % at each side clear (high confidence).
//   TikTok in-feed, measured by third parties: bottom 440–660 px clear (content y ≤ 1260); right action rail.
// So captions live in one universal box that clears all of them: x 120–960, y 1000–1250. Graphics (cards, title chip,
// scenes) stay inside y 270–1250. Organic-only posts could go lower (y 1440), but one box keeps every video safe
// wherever it's posted.
export const SAFE = { top: 270, bottom: 1250, side: 120 } as const;
export const CAPTION_BOX = { top: 1000, bottom: 1250, left: 120, right: 960 } as const;
/** Caption top stays at least this far under the chin (never over the mouth). */
export const CHIN_GAP = 40;

/** Centre y for a caption block of height h: under the chin when possible, always inside the caption box. When the
 *  two conflict (a low face), the box wins: the platform overlay hides more than a chin. */
export function captionCentre(h: number, chin: number | null): number {
  const min = CAPTION_BOX.top + h / 2, max = CAPTION_BOX.bottom - h / 2;
  const want = chin == null ? (CAPTION_BOX.top + CAPTION_BOX.bottom) / 2 : chin + CHIN_GAP + h / 2;
  return Math.round(Math.max(min, Math.min(max, want)));
}
