"use client";
// An answer's words, shown at a steady pace. They arrive unevenly (nothing for some seconds while the AI thinks, then
// a page at once), so what's on screen follows behind and catches up evenly; when the answer is finished, the rest
// still flows in before it settles.
import { useEffect, useRef, useState } from "react";

/** The slowest it goes (characters a second), and how long a big piece takes to come in. */
const SLOWEST = 180, SPREAD = 1.4;

/** Where to cut so that the part shown is whole words and whole table rows, with no half-written link or bold. */
export function cutAt(text: string, n: number): string {
  if (n >= text.length) return text;
  let s = text.slice(0, n);
  const space = s.search(/\s\S*$/);
  if (space > 0) s = s.slice(0, space);
  const line = s.slice(s.lastIndexOf("\n") + 1);
  if (/^\s*\|/.test(line)) return s.slice(0, s.length - line.length).trimEnd();
  const link = line.lastIndexOf("[");
  if (link >= 0 && !/^\[[^\]]*\](\([^)]*\)|[^(]|$)/.test(line.slice(link))) s = s.slice(0, s.length - line.length + link);
  else if (link >= 0 && /^\[[^\]]*\]$/.test(line.slice(link))) s = s.slice(0, s.length - line.length + link);
  const last = s.slice(s.lastIndexOf("\n") + 1);
  if ((last.match(/\*\*/g)?.length ?? 0) % 2) s = `${s}**`.replace(/\*\*\*\*$/, "");
  return s;
}

/** How far each answer watched in this visit has come in: kept outside the screen, which draws the message afresh when
 *  the chat is saved or caught up with the server. */
const come = new Map<string, { id: string; n: number; seen: string }>();
/** This answer was watched while it was being written. */
export const watch = (id: string) => { if (!come.has(id)) come.set(id, { id, n: 0, seen: "" }); };
export const wasWatched = (id: string) => come.has(id);

/** `id`: the answer being watched (kept after it finishes, until its words are all in). `whole`: everything there is of
 *  it so far. `busy` until all of it shows. Someone who asked for less motion gets it as it comes. */
export function useReveal(id: string | undefined, whole: string, finished: boolean): { text: string; busy: boolean } {
  const none = useRef({ id: "", n: 0, seen: "" });
  if (id) watch(id);
  const a = (id && come.get(id)) || none.current;
  const at = useRef(a); at.current = a;
  const [, draw] = useState(0);
  const calm = typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
  // The finished words differ from what came in (a line said before the work isn't part of the answer): carry on from
  // where they part.
  if (a.n && !whole.startsWith(a.seen)) { let i = 0; while (i < a.seen.length && a.seen[i] === whole[i]) i++; a.n = i; }
  if (calm || typeof document !== "undefined" && document.hidden) a.n = whole.length;
  a.seen = whole.slice(0, a.n);
  const target = useRef(whole); target.current = whole;
  const more = a.n < whole.length;
  useEffect(() => {
    if (!more) return;
    let last = performance.now(), frame = 0, drawn = 0;
    const step = (now: number) => {
      const p = at.current, left = Math.max(0, target.current.length - p.n), was = p.n;
      p.n = Math.min(target.current.length, p.n + (Math.max(SLOWEST, left / SPREAD) * Math.min(100, Math.max(0, now - last))) / 1000);   // a frame can be stamped a little before now
      last = now;
      if (p.n > was && (now - drawn > 45 || p.n >= target.current.length)) { drawn = now; draw((x) => x + 1); }
      // Until it has been drawn with nothing left (`more`), caught up or not: words that arrive in this very frame keep
      // `more` true, so nothing would start it again.
      frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
    return () => cancelAnimationFrame(frame);
  }, [more, id]);
  return { text: finished && !more ? whole : cutAt(whole, Math.floor(a.n)), busy: !!id && more };
}
