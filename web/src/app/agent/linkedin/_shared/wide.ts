"use client";
// True on desktop widths (≥1024px): full-width tables and side-by-side views; phones keep the row cards.
import { useSyncExternalStore } from "react";

const q = "(min-width: 1024px)";
export function useWide(): boolean {
  return useSyncExternalStore(
    (cb) => { const m = window.matchMedia(q); m.addEventListener("change", cb); return () => m.removeEventListener("change", cb); },
    () => window.matchMedia(q).matches,
    () => true,
  );
}
