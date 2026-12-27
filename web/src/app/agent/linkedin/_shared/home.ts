"use client";
// The five media agents' own data, through the seam: `<agent>.home` (Work rows and the needs-you count) and
// `<agent>.profile` (the profile card). Each media agent serves both from lib/data/demo/<agent>.ts with the helpers
// mediaHome(work) and mediaProfile(key) in lib/data/demo/linkedin.ts (contracts/linkedin.ts: MediaHomeView, MediaProfileView).
import { useView } from "@/components/agent-ui/kit";
import type { MediaHomeView, MediaProfileView, MediaWorkRow } from "@/contracts/linkedin";
import type { ViewId } from "@/contracts/shape";
import type { MediaKey, MediaSpec } from "./types";

export type MediaHome = { work: MediaWorkRow[]; needs: number; counts: Record<MediaWorkRow["group"], number> };

/** An agent's Work and needs-you count. Until an agent serves `<agent>.home`, its spec's legacy `work` stands in. */
export function useMediaHome(spec: Pick<MediaSpec, "key" | "work">): MediaHome {
  const d = useView(`${spec.key}.home` as ViewId).data as unknown as MediaHomeView | undefined;
  if (d) return { work: d.rows, needs: d.summary.needs, counts: d.summary };
  const work = spec.work ?? [];
  const n = (g: MediaWorkRow["group"]) => work.filter((w) => w.group === g).length;
  return { work, needs: n("needs"), counts: { needs: n("needs"), running: n("running"), waiting: n("waiting"), scheduled: n("scheduled"), done: n("done") } };
}

/** An agent's profile card spec, once it serves `<agent>.profile`. */
export function useMediaProfile(key: MediaKey) {
  return (useView(`${key}.profile` as ViewId).data as unknown as MediaProfileView | undefined)?.summary.profile;
}
