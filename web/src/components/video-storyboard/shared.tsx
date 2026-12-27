"use client";
// Video editor (components/video-storyboard.tsx): the view's types, the player, font previews, moment labels and the
// small helpers every panel shares.
import type { JobView } from "@/pipeline/video/jobs";
import type { Framing } from "@/video/v2/framing";
import { useRef, useState, useEffect } from "react";
import type { Shot, Piece } from "@/video/v2/kit";
import { type Effect, EFFECTS } from "@/components/video-effects";

type Version = { n: number; at: string; by: "claude" | "you"; why: string };
type Comment = { id: string; beat: number | null; beats?: number[]; quote?: string; who: "you" | "claude"; text: string; at: string; t?: number; version?: number; pending?: boolean };
type Rule = { id: string; text: string; from?: string; at: string };
export type V2View = JobView & { versions: Version[]; comments: Comment[]; lines: { s: number; e: number; text: string }[]; duration: number; framing?: Framing | null;
  rules?: Rule[]; previews?: string[]; previewWorking?: string | null; exports?: Exports; hookClips?: string[]; script?: unknown; alts?: Record<string, { id: string; title: string; why: string; kind: string }[]>; altsWorking?: boolean; hooksWorking?: string | null; hooksError?: string | null; words?: { w: string; s: number; e: number }[]; library?: { name: string; use: string; slot: string }[]; captionStyles?: { name: string; use: string }[] };

/** Library file names in plain words: "whooshSoft" → "Soft whoosh", "oneoff heartbeat 1" → "Heartbeat". */
export const soundName = (n: string) => {
  const w = n.replace(/^(oneoff|sfx|texture|hit|ui)[\s_-]+(?=\w)/i, (m) => (/^hit/i.test(m) ? "hit " : "")).replace(/([a-z])([A-Z])/g, "$1 $2").replace(/[_-]+/g, " ").replace(/\s*\d+$/, "").trim().toLowerCase().split(/\s+/);
  const soft = w.indexOf("soft"); if (soft > 0) { w.splice(soft, 1); w.unshift("soft"); }
  const t = w.join(" "); return t ? t[0].toUpperCase() + t.slice(1) : n;
};
export const clock = (t: number) => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;
const FACE = new Set(["story", "aside", "promise"]);

export async function post(id: string, body: unknown): Promise<V2View> {
  const r = await fetch(`/api/video/${id}/v2`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const d = await r.json();
  if (!r.ok) throw new Error(d.error ?? "Couldn't do that");
  return d;
}

export type PlayerEl = HTMLElement & { seek?: (t: number) => void; play?: () => void; pause?: () => void };
export function Player({ src, poster, onTime, onEnded, api }: { src: string; poster?: string; onTime: (t: number) => void; onEnded: () => void; api: (el: PlayerEl | null) => void }) {
  const ref = useRef<PlayerEl>(null);
  const [ready, setReady] = useState(false);
  useEffect(() => { import("@hyperframes/player").then(() => setReady(true)).catch(() => setReady(false)); }, []);
  useEffect(() => {
    const el = ref.current; api(el); if (!el) return;
    const t = (e: Event) => onTime(Number((e as CustomEvent).detail?.currentTime ?? 0));
    el.addEventListener("timeupdate", t); el.addEventListener("ended", onEnded);
    return () => { el.removeEventListener("timeupdate", t); el.removeEventListener("ended", onEnded); };
  }, [ready, onTime, onEnded, api]);
  if (!ready) return <div className="vx-player vx-skel" style={poster ? { backgroundImage: `url(${poster})`, backgroundSize: "cover" } : undefined} />;
  // @ts-expect-error custom element
  return <hyperframes-player ref={ref} class="vx-player" src={src} width="1080" height="1920" assets-loading-ui="none" />;
}

/** Load a Google Font into the page for previews (only the letters shown). */
const loaded = new Set<string>();
export function useFontPreview(family?: string, weight?: number, text = "AaBbCc 123") {
  useEffect(() => {
    if (!family || loaded.has(family + weight)) return; loaded.add(family + weight);
    const l = document.createElement("link"); l.rel = "stylesheet";
    l.href = `https://fonts.googleapis.com/css2?family=${encodeURIComponent(family).replace(/%20/g, "+")}${weight ? `:wght@${weight}` : ""}&text=${encodeURIComponent(text)}&display=swap`;
    document.head.appendChild(l);
  }, [family, weight, text]);
}

// ── The editor: one screen. Your words (or pictures) on the left, the video playing on the right
// with three cards for the whole video's look, and Claude in a bar at the bottom. Nothing locks: a change waits its
// turn while Claude works, and Undo goes back a version.
const CATS = ["No graphics", "Text on screen", "Numbers", "Images & video", "More styles"] as const;
type Cat = (typeof CATS)[number];
export const CAT_OF: Record<string, Cat> = Object.fromEntries([
  ...["k-behind", "k-masthead", "k-room", "word-pop-line", "headline-slam", "kinetic-type-swap", "line-by-line-slide", "strikethrough-replace", "k-tiles", "icons-fall", "k-chat", "chat-thread", "pill", "comment-cta", "follow-card", "lt-mask-reveal"].map((id) => [id, "Text on screen"]),
  ...["count-up", "slot-machine-roll", "number-wheel", "gloss-sweep", "comparison-split", "svg-stroke-trace", "flip-countdown", "timecode", "k-chips"].map((id) => [id, "Numbers"]),
  ...["k-phone", "k-cards", "raw-take-card", "editor-timeline", "storyboard-doc", "chapter-card", "grade-split-reveal", "whiteboard-ink"].map((id) => [id, "Images & video"]),
  ["k-moody", "No graphics"],
]) as Record<string, Cat>;
/** One-tap asks that fit what's selected: this line's own words and graphic, or the whole video. */
export function suggest(sh: Shot | undefined, line: string | undefined, all: Effect[]): string[] {
  if (!sh || !line) return ["Fewer graphics overall", "A stronger first 3 seconds", "Calmer: fewer sounds"];
  const words = line.replace(/[^\p{L}\p{N}$%,' ]/gu, " ").split(/\s+/).filter(Boolean);
  const ni = words.findIndex((w) => /\d/.test(w));
  // "4 million", "30 percent": the number with its scale word.
  const num = ni < 0 ? undefined : /^(thousand|million|billion|percent|x|k)$/i.test(words[ni + 1] ?? "") ? `${words[ni]} ${words[ni + 1]}` : words[ni];
  const key = num ?? ((sh.gold && words.find((w) => w.toLowerCase().includes(sh.gold!.toLowerCase()))) || [...words].sort((a, b) => b.length - a.length)[0] || "");
  const out: string[] = [];
  if (isFace(sh)) { out.push(`Put “${key.toUpperCase()}” big on screen`); if (num) out.push(`Count up to ${num}`); out.push("Show it as a picture"); }
  else { out.push(`Make “${key}” bigger`); if (num && !/count|roll|flip|wheel/i.test(label(sh, all))) out.push(`Count up to ${num} instead`); out.push("Simpler: fewer words on screen"); out.push("No graphic here, just me"); }
  return out.slice(0, 3);
}
/** The words a shot shows, for "Words shown" (only pieces whose words can be typed in). */
export const shownText = (sh: Shot) => {
  const p = sh.pieces.find((x) => ["behind", "type", "pill", "cta", "chat"].includes(x.kind)) as Piece | undefined;
  if (!p) return null;
  if (p.kind === "type") return { p, text: p.lines.map((l) => l.text).join(" / ") };
  return { p, text: (p as { text: string }).text };
};
export const withText = (sh: Shot, p: Piece, text: string): Shot => ({ ...sh, pieces: sh.pieces.map((x) => x !== p ? x
  : x.kind === "type" ? { ...x, lines: text.split("/").map((t, j) => ({ ...(x.lines[j] ?? x.lines[x.lines.length - 1]), text: t.trim() })).filter((l) => l.text) }
  : { ...x, text } as Piece) });
export const isFace = (s: Shot) => FACE.has(s.role ?? "") || !s.pieces.some((p) => p.kind !== "grade");
export const label = (s: Shot, all: Effect[]) => {
  if (isFace(s)) return s.stage === "isolate" ? "You on your brand color" : "Just you";
  const u = s.pieces.find((p) => p.kind === "use") as { name: string } | undefined;
  if (u && /^anim-/.test(u.name)) return "Full-screen animation";
  const e = u ? EFFECTS.find((x) => x.id === u.name) : all.find((x) => x.id === `k-${s.pieces.find((p) => p.kind !== "grade")?.kind}`);
  if (e) return e.name;
  const n = (s.note ?? "Graphic").split(/[.;]/)[0];
  return n.length > 46 ? n.slice(0, 46).replace(/\s\S*$/, "") + "…" : n;
};

export const NAMES: Record<string, { name: string; hint: string }> = { you: { name: "Just you", hint: "No graphics" }, colour: { name: "You on your brand color", hint: "Your room swapped for your color" } };

/** The four steps, as a stepper: numbered circles joined by a line; done steps ticked; the current one marked. */
export function Stepper({ at, onGo }: { at: number; onGo?: (n: number) => void }) {
  // The clip comes first, the look after it (default: Let Claude decide).
  const steps = ["Your clip", "Look", "Storyboard", "Edit & download"];
  return (
    <ol className="stp" aria-label="Steps">{steps.map((t, i) => { const n = i + 1, st = n < at ? "done" : n === at ? "on" : "next"; return (
      <li key={t} className={st} aria-current={n === at ? "step" : undefined}>
        <button disabled={!onGo || st === "next" && n > at + 1} onClick={() => onGo?.(n)}><i>{st === "done" ? "✓" : n}</i><span>{t}</span></button>
      </li>); })}</ol>
  );
}

type Exports = { feed: boolean; srt: boolean; cover: boolean; coverV?: number | null; coverBeat: number; hooks: { id: string; title: string; ready: boolean }[]; hooksWorking: string | null;
  post: { linkedin: string; instagram: string; hashtags: string[]; working?: boolean } | null };

export type AltView = { id: string; title: string; why: string; kind: string; hook?: boolean; shot?: Shot };
/** The four kinds of moment, as the customer reads them. */
export const kindName = (sh: Shot) => {
  const ps = sh.pieces.filter((p) => p.kind !== "grade");
  if (!ps.length) return "Just you";
  if (sh.stage === "takeover" || ps.some((p) => p.kind === "use" && p.name.startsWith("anim-"))) return "Full screen";
  if (sh.stage === "isolate" || ps.some((p) => p.kind === "behind")) return "Word behind";
  return "You + one graphic";
};
export const KIND_OF_ALT: Record<string, string> = { "FULL SCREEN": "Full screen", "WORD BEHIND": "Word behind", "YOU + ONE GRAPHIC": "You + one graphic", "JUST YOU": "Just you" };

export function Seg({ label, value, options, onPick, disabled }: { label: string; value: string; options: string[]; onPick: (v: string) => void; disabled?: boolean }) {
  return <section className="sb2-ctl"><span>{label}</span><div className="sb2-seg">{options.map((o) => <button key={o} className={value === o ? "on" : ""} disabled={disabled} onClick={() => value !== o && onPick(o)}>{o}</button>)}</div></section>;
}
/** "editor-v2-adam_closer.mp4" → "Editor v2 adam closer" */
export const niceName = (n: string) => { const t = n.replace(/\.[a-z0-9]{2,4}$/i, "").replace(/[-_]+/g, " ").replace(/\s+/g, " ").trim(); return t ? t[0].toUpperCase() + t.slice(1) : "Your video"; };
