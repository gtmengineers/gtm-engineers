"use client";
// The header switcher: the agent's name in the header opens a BoardUI
// menu: Chat, the agent's views (an icon each, a quiet count where it means something), the views you pinned, then
// Tools… One pick opens a view full width in the chat pane (?view=<id>; Back and Forward work) and the pill reads
// "Search & AI answers › Competitors"; Chat brings the thread back. The composer stays, asking about the view.
// Agents register views with addViews(); any panel's Pin adds to Pinned (kept in this browser for the demo).
import { useSearchParams } from "next/navigation";
import type { ViewId } from "@/contracts/shape";
import { useEffect, useState, useSyncExternalStore, type ComponentType, type ReactNode } from "react";
import { getLang, t, tx } from "@/lib/i18n";

type Icon = ComponentType<{ className?: string; "aria-hidden"?: boolean | "true" | "false" }>;
export type AgentView = {
  id: string;
  label: string;
  /** What opens: an artifact id the page resolves (its large view). */
  open: string;
  /** The view endpoint it reads (contracts/*); check:contracts requires one. */
  contract?: ViewId;
  icon?: Icon;
  /** A quiet count on the right, only where it means something. */
  count?: () => number | string | undefined;
  /** The composer's placeholder while this view is open ("Ask about your competitors…"). */
  placeholder?: string;
  /** The page itself, when the agent draws it (a focus line, the numbers that matter, then its table). */
  render?: () => ReactNode;
  /** No chat box under this view (Work is a list to act on, not a second place to type). */
  noAsk?: boolean;
};
export type Pin = { id: string; label: string; open: string };

const views = new Map<string, AgentView[]>();
/** An agent's views for its header menu. The last row is always "Tools…". */
export function addViews(agent: string, list: AgentView[]) { views.set(agent, list); }
export const agentViews = (agent?: string) => (agent ? views.get(agent) ?? [] : []);

type Saved = { pins: Record<string, Pin[]> };
const KEY = "gtm-phase-a-menu-pins";
const EMPTY: Saved = { pins: {} };
let saved: Saved | null = null;
const subs = new Set<() => void>();
function load(): Saved {
  if (saved) return saved;
  try { saved = { ...EMPTY, ...(JSON.parse(window.localStorage.getItem(KEY) ?? "null") ?? {}) }; } catch { saved = { ...EMPTY }; }
  return saved!;
}
function put(next: Saved) { saved = next; try { window.localStorage.setItem(KEY, JSON.stringify(next)); } catch { /* private window: this tab only */ } subs.forEach((f) => f()); }
const useSaved = () => useSyncExternalStore((f) => { subs.add(f); return () => subs.delete(f); }, load, () => EMPTY);

export const pinId = (open: string) => `pin-${open.replace(/[^a-z0-9]+/gi, "-").toLowerCase()}`;
export function usePins(agent?: string): Pin[] { const s = useSaved(); return agent ? s.pins[agent] ?? [] : []; }
export function pinView(agent: string, pin: Pin) { const s = load(); put({ pins: { ...s.pins, [agent]: [...(s.pins[agent] ?? []).filter((p) => p.id !== pin.id), pin] } }); }
export function unpinView(agent: string, id: string) { const s = load(); put({ pins: { ...s.pins, [agent]: (s.pins[agent] ?? []).filter((p) => p.id !== id) } }); }
export const useIsPinned = (agent?: string, open?: string) => { const s = useSaved(); return !!agent && !!open && (s.pins[agent] ?? []).some((p) => p.open === open); };

/** The open view (?view=), and a setter that pushes history so Back returns to the previous view (or the chat). */
export function useAgentView(): [string | undefined, (id?: string) => void] {
  const sp = useSearchParams();
  const [, rerender] = useState(0);
  useEffect(() => { const f = () => rerender((n) => n + 1); window.addEventListener("popstate", f); return () => window.removeEventListener("popstate", f); }, []);
  const view = sp?.get("view") ?? undefined;
  const set = (id?: string) => {
    const u = new URL(window.location.href);
    if (id) u.searchParams.set("view", id); else u.searchParams.delete("view");
    for (const k of ["open", "on", "x", "profile"]) u.searchParams.delete(k);
    window.history.pushState(null, "", u.pathname + (u.search ? u.search.replace(/%2C/g, ",").replace(/%3A/g, ":") : ""));
  };
  return [view, set];
}

/** The view (or pin) that's open for an agent, if any. */
export function useOpenView(agent?: string): (AgentView | (Pin & { icon?: Icon; placeholder?: string })) | undefined {
  const [view] = useAgentView();
  const pins = usePins(agent);
  if (!view) return undefined;
  return agentViews(agent).find((v) => v.id === view) ?? pins.find((p) => p.id === view);
}
/** The composer's placeholder for the open view ("Ask about your competitors…"), or undefined in the chat. */
export function useViewPlaceholder(agent: string): string | undefined {
  const v = useOpenView(agent);
  return v ? (v.placeholder ? tx(v.placeholder) : t("Ask about {view}…", { view: getLang() === "en" ? v.label.toLowerCase() : tx(v.label) })) : undefined;
}

/** Open an agent's view from anywhere (a typed ask, Help, ⌘K): on its page it's a ?view= push, else the page opens on it. */
export function goView(agent: string, id: string) {
  const path = `/agent/${agent}`;
  if (window.location.pathname.replace(/\/$/, "") === path) {
    const u = new URL(window.location.href); u.searchParams.set("view", id);
    for (const k of ["open", "on", "x", "profile"]) u.searchParams.delete(k);
    window.history.pushState(null, "", u.pathname + u.search);
  } else window.location.assign(`${path}?view=${encodeURIComponent(id)}`);
}
