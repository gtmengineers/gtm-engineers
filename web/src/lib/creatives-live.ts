"use client";
// Watching Creatives' background jobs from the new look (app/agent/creatives/_ui/live*.tsx): a made ad's versions
// (GET /api/ads/make?job=), videos (GET /api/video: the customer's own Claude Code or Codex makes them on this
// computer) and presenters (GET /api/ads/presenter). These routes don't signal the live channel, so, like LinkedIn's
// pictures (lib/ig-make.ts useFollow), a job in flight is looked at again while the tab is visible, and only while
// something is being made.
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { everyVisible, whenVisible } from "@/lib/poll";

export type MakeVersion = { state: "making" | "animating" | "ready" | "failed"; key?: string; video?: string; error?: string };
export type MakeJob = { state: "making" | "ready" | "failed"; versions: MakeVersion[] };

/** Looks at a made ad's job every few seconds until it's done; `on` gets each answer (null = it couldn't be read). */
export function followMakeJob(job: string, video: boolean, on: (j: MakeJob | null) => void): () => void {
  let stop = false; let t: ReturnType<typeof setTimeout> | null = null; let off: (() => void) | null = null;
  const look = async () => {
    const j = await fetch(`/api/ads/make?job=${encodeURIComponent(job)}`).then((x) => x.json()).catch(() => null) as (MakeJob & { error?: string }) | null;
    if (stop) return;
    if (!j || j.error) { on(null); return; }
    on(j);
    if (j.state === "making") next();
  };
  const next = () => { t = setTimeout(() => { off = whenVisible(() => { void look(); }); }, video ? 6000 : 3000); };
  next();
  return () => { stop = true; if (t) clearTimeout(t); off?.(); };
}

/* ================================================================ Videos (/api/video) */

export type VideoKind = "talk" | "webinar" | "recreate" | "presenter";
export type VideoStage = "uploading" | "planning" | "plan" | "making" | "review" | "approved" | "failed";
export type VideoAI = { ready: boolean; engine?: "claude" | "codex"; name?: string; say?: string };
export type VideoPay = "fal" | "higgsfield" | null;
export type PlanClip = { n: number; title: string; hook: string; why: string; start: number; end: number; seconds: number; text: string; drop: [number, number][]; keep?: boolean };
export type CutPlan = { clips: PlanClip[]; fixes: { heard: string; meant: string }[]; notes: string };
export type PlanShot = { n: number; seconds: number; shows: string; says: string; onscreen: string };
export type ShotPlan = { shots: PlanShot[]; reference: { hook: string; why: string; seconds: number }; notes: string };
export type VideoClip = { n: number; title: string; hook: string; seconds: number; state: "ready" | "approved"; note: string; video: string; cover: string };
export type Video = {
  id: string; kind: VideoKind; name: string; created_at: string; stage: VideoStage;
  step: string | null; pct: number | null; error: string | null; failed_stage: string | null;
  engine: "claude" | "codex" | null; tools_ready: boolean;
  choices: { shape: string; pace: string; captions: boolean; clips: number; clip_secs: [number, number]; topic: string; note: string; product: string; audience: string; script: string; presenter: string };
  size: number; received: number; duration?: number; waiting: "" | "plan" | "clips"; said?: string[];
  plan?: CutPlan | ShotPlan; clips: VideoClip[];
};
export type VideoList = { videos: Video[]; ai: VideoAI; pay: VideoPay };
export const videoRunning = (v: Pick<Video, "stage">) => v.stage === "planning" || v.stage === "making";
export const isShotPlan = (p: CutPlan | ShotPlan | undefined): p is ShotPlan => !!p && "shots" in p;

async function answer<T>(r: Response | null, fail: string): Promise<T> {
  const j = r ? await r.json().catch(() => ({})) : {};
  if (!r?.ok || (j as { error?: string }).error) throw new Error((j as { error?: string }).error ?? fail);
  return j as T;
}
const postJson = (url: string, body: object) => fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);

/** Start a video: footage kinds answer the upload's piece size; a presenter video starts by itself. */
export const createVideo = async (body: object) => answer<{ id: string; partBytes?: number }>(await postJson("/api/video", body), "Couldn't start · try again");
/** One action on a video (approve_plan · change · approve_clip · unapprove_clip · retry); answers the updated video. */
export const videoAct = async (id: string, body: object) => answer<Video>(await postJson(`/api/video/${encodeURIComponent(id)}`, body), "That didn't work · try again");
export const deleteVideo = async (id: string) => { await answer<{ ok: boolean }>(await postJson(`/api/video/${encodeURIComponent(id)}`, { action: "delete" }), "Couldn't delete it · try again"); };

/** A kind's videos, whether the customer's AI can make videos here, and who is billed for paid kinds; looked at again
 *  every 8 s while one is being planned or made. */
export function useVideos(kind: VideoKind) {
  const [d, setD] = useState<VideoList | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(`/api/video?kind=${kind}`, { cache: "no-store" }).then((r) => answer<VideoList>(r, "Couldn't load your videos")).then((j) => { setD(j); setErr(""); }).catch((e: Error) => setErr(e.message)), [kind]);
  useEffect(() => { void load(); }, [load]);
  const busy = !!d?.videos.some(videoRunning);
  useEffect(() => { if (!busy) return; return everyVisible(() => { void load(); }, 8000); }, [busy, load]);
  return { d, err, setErr, load };
}

/** One video, looked at again every 3 s while it's being planned or made. */
export function useVideo(id: string) {
  const [v, setV] = useState<Video | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch(`/api/video/${encodeURIComponent(id)}`, { cache: "no-store" }).then((r) => answer<Video>(r, "Couldn't load this video")).then((j) => { setV(j); setErr(""); }).catch((e: Error) => setErr(e.message)), [id]);
  useEffect(() => { void load(); }, [load]);
  const busy = !!v && videoRunning(v);
  useEffect(() => { if (!busy) return; return everyVisible(() => { void load(); }, 3000); }, [busy, load]);
  return { v, setV, err, setErr, load };
}

/** Uploads in flight, kept outside the panel so closing it doesn't stop the upload. */
export type VideoUpload = { received: number; size: number; done: boolean; error?: string };
const ups = new Map<string, VideoUpload>(); const upSubs = new Set<() => void>();
const setUp = (id: string, u: VideoUpload) => { ups.set(id, u); upSubs.forEach((f) => f()); };
const subUp = (f: () => void) => { upSubs.add(f); return () => { upSubs.delete(f); }; };
export function useVideoUpload(id: string): VideoUpload | undefined { return useSyncExternalStore(subUp, () => ups.get(id), () => undefined); }

const files = new Map<string, { file: File; step: number }>();
/** Sends the recording in pieces, in order; the plan starts by itself after the last one. */
export async function uploadVideo(id: string, file: File, partBytes: number, from = 0): Promise<void> {
  const size = file.size; const step = Math.max(1, partBytes); const parts = Math.max(1, Math.ceil(size / step));
  files.set(id, { file, step });
  setUp(id, { received: Math.min(size, from * step), size, done: false });
  for (let n = from; n < parts; n++) {
    let ok: { received: number; done: boolean } | null = null; let why = "The upload stopped · try again";
    for (let go = 0; go < 3 && !ok; go++) {
      const r = await fetch(`/api/video/${encodeURIComponent(id)}/upload?part=${n}`, { method: "POST", headers: { "content-type": "application/octet-stream" }, body: file.slice(n * step, (n + 1) * step) }).catch(() => null);
      try { ok = await answer<{ received: number; done: boolean }>(r, why); } catch (e) { why = (e as Error).message; if (r && r.status < 500) break; }
    }
    if (!ok) { setUp(id, { received: ups.get(id)?.received ?? 0, size, done: false, error: why }); return; }
    setUp(id, { received: Math.min(size, ok.received), size, done: ok.done || n === parts - 1 });
  }
  files.delete(id);
}
/** Carries a stopped upload on from the piece it stopped at (only while the app still holds the file). */
export function retryUpload(id: string): boolean {
  const f = files.get(id); const u = ups.get(id); if (!f || !u) return false;
  void uploadVideo(id, f.file, f.step, Math.floor(u.received / f.step)); return true;
}

/* ================================================================ Presenters (/api/ads/presenter) */

export type Presenter = { id: string; name: string; persona: string | null; still_key: string; source: "made" | "customer" };

/** The company's presenters and presenter videos; looked at again every 8 s while a video is being made. */
export function usePresenters() {
  const [d, setD] = useState<({ presenters: Presenter[] } & VideoList) | null>(null); const [err, setErr] = useState("");
  const load = useCallback(() => fetch("/api/ads/presenter", { cache: "no-store" }).then((r) => r.json()).then((j) => { if (j.error) setErr(j.error); else setD({ ...j, presenters: j.presenters ?? [], videos: j.videos ?? [], ai: j.ai ?? { ready: false }, pay: j.pay ?? null }); }).catch(() => setErr("Couldn't load presenters")), []);
  useEffect(() => { void load(); }, [load]);
  const busy = !!d?.videos.some(videoRunning);
  useEffect(() => { if (!busy) return; return everyVisible(() => { void load(); }, 8000); }, [busy, load]);
  return { d, err, setErr, load };
}
