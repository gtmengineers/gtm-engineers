// The demo "server": each area module (lib/data/demo/<area>.ts) registers handlers that answer its contracts from the
// demo data, and owns that data's state. Screens never import demo data; they ask through the hooks.
import { PAGE, type ListQuery, type Page } from "@/contracts/shape";
import { changeBus, type Key } from "../adapter";
import type { AreaDef } from "@/lib/views/toolkit";

export type DemoArea = AreaDef;

type AnyFn = (arg: never) => unknown;
export const handlers = { views: new Map<string, AnyFn>(), things: new Map<string, AnyFn>(), lists: new Map<string, AnyFn>(), actions: new Map<string, AnyFn>() };

/** Called once by each area module at load. */
export function registerDemo(def: DemoArea) {
  for (const [kind, map] of Object.entries(handlers) as [keyof typeof handlers, Map<string, AnyFn>][]) {
    for (const [k, fn] of Object.entries(def[kind] ?? {})) if (fn) map.set(k, fn as AnyFn);
  }
}

/* ------------------------------------------------------------------ versions and change signals */

export const bus = changeBus();
/** Areas whose data loads asynchronously (Search's demo files) register the promise; preload waits for it. */
export const readyPromises: Promise<unknown>[] = [];
export const whenReady = (p: Promise<unknown>) => { readyPromises.push(p); };
/** Live counts an area changed in this session (a keyword tracked): the Library index shows these over its own. */
export const liveCounts = new Map<string, number>();
let version = 1;
const stamp = "2026-12-08T09:00:00.000Z";
/** Tell open screens something changed: they refetch that key (and only if on screen). No key = everything. */
export function changed(...keys: Key[]) {
  version += 1;
  if (!keys.length) bus.emit([]);
  for (const k of keys) bus.emit(k);
}

/** The one response shape, filled. */
export function page<S, R = never>(summary: S, rows: R[] = [], nextCursor: string | null = null): Page<S, R> {
  return { version, summary, rows, nextCursor, updatedAt: stamp };
}
/** A list's first page (PAGE rows) from the cursor; the total stays in the summary. */
export function pageOf<S, R>(summary: S, all: R[], q?: ListQuery, size = PAGE): Page<S, R> {
  const from = Number(q?.cursor ?? 0) || 0;
  const rows = all.slice(from, from + size);
  return page(summary, rows, from + size < all.length ? String(from + size) : null);
}
