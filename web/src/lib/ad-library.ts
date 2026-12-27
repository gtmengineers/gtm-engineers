"use client";
// The Ad library on the client: fetched once per visit from /api/ads/library, shared by the library and Make an ad.
import { useEffect, useState } from "react";
import type { AdTags, TagKey } from "@/lib/ad-tags";

export type LibAd = {
  id: string; company: string; slug: string; domain: string; group: string;
  format: "Image" | "Video" | "Carousel" | "Document" | "Text" | "Other";
  headline: string; copy: string; runsAs: number; ranDays: number | null;
  pic: string | null; w: number | null; h: number | null;
  hook: string; offer: string; firstSeen: string; source: string;
  /** the MP4 on R2 (video ads) and the ad's button, from one ad lookup each */ video?: string | null; cta?: string | null;
  /** read from the picture and words by a vision model (scripts/ad-library-tags.ts) */ tags?: AdTags;
};
export type Library = { updated: string; ads: LibAd[] };

/** A creative rerun as this many ads or more is "Proven": LinkedIn shares no results for US ads, so reruns are the sign. */
export const PROVEN = 10;
export const GROUP_ORDER = ["Sales & marketing", "Finance", "HR & people", "Security", "Dev & data", "AI", "Work tools", "Contracts", "Enterprise"];
export const fileSrc = (key: string) => `/api/ads/file?k=${encodeURIComponent(key)}`;
export const liUrl = (id: string) => `https://www.linkedin.com/ad-library/detail/${id}`;

let cache: Library | null = null; let pending: Promise<Library | null> | null = null;
async function load(): Promise<Library | null> {
  if (cache) return cache;
  pending ??= fetch("/api/ads/library").then((r) => (r.ok ? r.json() : null)).then((j) => (cache = j)).catch(() => null).finally(() => { pending = null; });
  return pending;
}

export function useAdLibrary(): { lib: Library | null; loaded: boolean } {
  const [lib, setLib] = useState<Library | null>(cache); const [loaded, setLoaded] = useState(!!cache);
  useEffect(() => { let on = true; void load().then((l) => { if (on) { setLib(l); setLoaded(true); } }); return () => { on = false; }; }, []);
  return { lib, loaded };
}

// ---- funnel stage ----
export const STAGES = ["Awareness", "Consideration", "Conversion"] as const;
export type Stage = (typeof STAGES)[number];
export const STAGE_HINT: Record<Stage, string> = {
  Awareness: "Gets the name known: a claim, a launch, the brand. No ask beyond a click",
  Consideration: "Helps buyers compare: reports, guides, events, proof, customer stories",
  Conversion: "Asks for the sale: demo, trial, sign-up, pricing, an offer",
};
/** From the offer, the hook, the button and the words. */
export function stageOf(a: LibAd): Stage {
  if (a.tags?.stage) return a.tags.stage as Stage;
  const t = `${a.headline} ${a.copy} ${a.cta ?? ""}`.toLowerCase();
  if (a.offer === "Demo" || a.offer === "Free trial" || /\b(sign up|request demo|book (a )?(demo|call|meeting)|get (a )?(demo|quote)|talk to (sales|an expert)|start (your )?free|try (it )?free|free trial|get started|pricing|% off|discount|switch (to|from)|apply now|(product|self-guided|interactive) (tour|demo)|take the .{0,12}tour|see it (in action|for yourself)|watch (a|the) demo|upgrade|demo)\b/.test(t)) return "Conversion";
  if (a.offer === "Report or guide" || a.offer === "Event" || a.format === "Document" || ["Customer story", "Number", "Proof (analyst / award)", "Before / after"].includes(a.hook)
    || /\b(how to|how (we|they|leading)|case study|webinar|guide|playbook|report|benchmark|compare|vs\.?|checklist|template|learn how|see how|download|register|why .{0,20} (use|choose|switch))\b/.test(t)) return "Consideration";
  return "Awareness";
}

// ---- the wall's order: never the same company's ads side by side ----
/** A seeded shuffle, so the mix is stable for a day and different the next. */
function shuffle<T>(list: T[], seed: number): T[] {
  const a = [...list]; let s = seed >>> 0;
  for (let i = a.length - 1; i > 0; i--) { s = (s * 1664525 + 1013904223) >>> 0; const j = s % (i + 1); [a[i], a[j]] = [a[j]!, a[i]!]; }
  return a;
}
/** Reorders so no company appears twice within `gap` places (the masonry puts neighbors within about two rows of each
 *  other in that window), keeping the given order otherwise. */
export function spread(list: LibAd[], gap: number): LibAd[] {
  const rest = [...list]; const out: LibAd[] = [];
  while (rest.length) {
    const recent = new Set(out.slice(-gap).map((a) => a.company));
    const recentGroup = out.at(-1)?.group; const recentFmt = out.slice(-2).map((a) => a.format);
    let i = rest.findIndex((a) => !recent.has(a.company) && a.group !== recentGroup && !(recentFmt.length === 2 && recentFmt.every((f) => f === a.format)));
    if (i < 0) i = rest.findIndex((a) => !recent.has(a.company));
    if (i < 0) i = 0;
    out.push(rest.splice(i, 1)[0]!);
  }
  return out;
}
/** "Mixed", the first view: pictures first, Proven spread through the top, a different order each day. */
export function mixed(list: LibAd[], gap: number, day = Math.floor(Date.now() / 86_400_000)): LibAd[] {
  const withPic = list.filter((a) => a.pic); const noPic = list.filter((a) => !a.pic);
  const proven = shuffle(withPic.filter((a) => a.runsAs >= PROVEN), day); const other = shuffle(withPic.filter((a) => a.runsAs < PROVEN), day + 1);
  // One Proven ad in every three near the top, then the rest.
  const base: LibAd[] = []; while (proven.length || other.length) { if (proven.length) base.push(proven.shift()!); if (other.length) base.push(other.shift()!); if (other.length) base.push(other.shift()!); }
  return spread([...base, ...noPic], gap);
}

/** One tag's value: the vision model's, else what the words alone gave (before tagging finished). */
export function tagOf(a: LibAd, k: TagKey): string {
  if (k === "stage") return stageOf(a);
  const t = a.tags?.[k]; if (t) return t;
  return k === "hook" ? a.hook : k === "offer" ? (a.offer === "No offer" ? "None" : a.offer) : "";
}
