"use client";
import { t, msg, tx } from "@/lib/i18n";

// Small data helpers Search needs, kept inside the agent so nothing here imports an old screen's file (coordinator,
// 7 Dec: Search uses no part of the old app). Each mirrors the app's own helper of the same name; the data and the
// server calls are the same, only the home moved.
import { useEffect, useState, useSyncExternalStore } from "react";
import { useGtm } from "@/lib/gtm";
import { isLive } from "@/lib/mode";
import { sharedJson } from "@/lib/poll";
import { act } from "./workspace";
import { fmtClock } from "@/lib/dates";

import { live } from "./live";
/* ---------------------------------------------------------------- who I am (one /api/account read per tab) */
let cached: { name: string; email: string } | null = null;
let asking: Promise<{ name: string; email: string }> | null = null;
function loadMe(): Promise<{ name: string; email: string }> {
  asking ??= live("search.live.account", {}).then(({ body: j }) => (cached = { name: String(j.name ?? ""), email: String(j.email ?? "").toLowerCase() }))
    .catch(() => { asking = null; return { name: "", email: "" }; });
  return asking;
}
/** The signed-in person's name (what they typed when joining, else LinkedIn's once connected); never "You". */
export function useMyName(): string {
  const g = useGtm();
  const [n, setN] = useState(cached?.name ?? "");
  useEffect(() => { if (cached) return; let on = true; void loadMe().then((m) => { if (on) setN(m.name); }); return () => { on = false; }; }, []);
  const li = g.social.accounts.profile.connected ? g.social.accounts.profile.name : "";
  return ((n && n !== "Owner" ? n : "") || (li && li !== "You" ? li : "")).trim();
}
/** The signed-in person's email (lowercase), "" until known. */
export function useMyEmail(): string {
  const [e, setE] = useState(cached?.email ?? "");
  useEffect(() => { if (cached) return; let on = true; void loadMe().then((m) => { if (on) setE(m.email); }); return () => { on = false; }; }, []);
  return e;
}

/* ---------------------------------------------------------------- the wallet and locked modules (/api/credits/me) */
type Me = { locked?: string[]; prices?: Record<string, number>; balance?: number; available?: number };
let me: Me | null = null; let loading = false;
const subs = new Set<() => void>();
const emit = () => subs.forEach((f) => f());
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };
export async function refreshCredits() {
  if (loading) return; loading = true;
  try { const r = await live("search.live.creditsMe", {}); if (r.ok) { me = r.body; emit(); } } catch { /* offline demo */ }
  loading = false;
}
export function useCredits(): Me | null {
  const v = useSyncExternalStore(subscribe, () => me, () => null);
  useEffect(() => { if (!me) void refreshCredits(); }, []);
  return v;
}
const DEMO_LOCKED = (process.env.NEXT_PUBLIC_DEMO_LOCKED ?? "").split(",").map((x) => x.trim()).filter(Boolean);
/** Modules this company hasn't unlocked; empty until the server answers. */
export function useLocked(): Set<string> {
  const m = useCredits();
  return new Set(isLive() ? m?.locked ?? [] : DEMO_LOCKED);
}
/** What the card processor charges on a top-up: 4% + $0.40 (we keep none of it). */
export const feeFor = (amount: number, auto = false) => { const total = Math.ceil(((amount + 0.4) / (1 - (0.04 + (auto ? 0.005 : 0)))) * 100 - 1e-9) / 100; return { fee: Math.round((total - amount) * 100) / 100, total }; };

/* ---------------------------------------------------------------- live Search Console flag */
/** On live, the "Search Console connected" flag follows the server's real connection. */
export function useLiveConnectionFlags(flag: boolean) {
  const [server, setServer] = useState<boolean | null>(null);
  useEffect(() => {
    if (!isLive()) return; let on = true;
    sharedJson("/api/connections", 60_000).then((j: unknown) => { const list = (j as { connections?: { key: string; status: string }[] })?.connections ?? []; if (on) setServer(list.some((c) => c.key === "search-console" && c.status === "active")); }).catch(() => {});
    return () => { on = false; };
  }, []);
  useEffect(() => { if (server !== null && server !== flag) act.syncConnected("searchConsole", server); }, [server, flag]);
}

/* ---------------------------------------------------------------- schedules */
export type Every = "night" | "2xweek" | "week" | "2weeks" | "month" | "3months";
export type Cadence = { every: Every; weekday?: number; nth?: number; time: string; tz?: string };
const DAYS = [msg("Sunday"), msg("Monday"), msg("Tuesday"), msg("Wednesday"), msg("Thursday"), msg("Friday"), msg("Saturday")];
const NTH = ["", msg("First"), msg("Second"), msg("Third"), msg("Fourth")];
/** "Every Monday at 12:30 PM", "First Monday of every month at 10:30 AM". */
export function describeCadence(c: Cadence) {
  const day = tx(DAYS[c.weekday ?? 1]!), at = fmtClock(c.time);
  if (c.every === "night") return t("Every day at {at}", { at });
  if (c.every === "2xweek") return t("Every {day} and {value2} at {at}", { day, value2: tx(DAYS[((c.weekday ?? 1) + 3) % 7]!), at });
  if (c.every === "week") return t("Every {day} at {at}", { day, at });
  if (c.every === "2weeks") return t("Every other {day} at {at}", { day, at });
  return t("{value1} {day} of {value3} at {at}", { value1: tx(NTH[c.nth ?? 1]!), day, value3: c.every === "3months" ? t("every 3rd month") : t("every month"), at });
}

/* ---------------------------------------------------------------- logos */
const FILES: Record<string, string> = {
  linkedin: "linkedin.svg", claude: "claude.svg", anthropic: "anthropic.svg", chatgpt: "chatgpt.svg", openai: "chatgpt.svg", gemini: "gemini.svg", perplexity: "perplexity.svg",
  "ai overview": "google.svg", google: "google.svg", "search console": "google_search_console.svg", "google search console": "google_search_console.svg",
  "google analytics": "google_analytics.svg", github: "github.svg", webflow: "webflow.svg", wordpress: "wordpress.svg", framer: "framer.svg", shopify: "shopify.svg",
  slack: "slack.svg", notion: "notion.svg", hubspot: "hubspot.svg", gmail: "gmail.svg", "google drive": "google_drive.svg", "google docs": "google_drive.svg",
  bing: "bing.svg", "bing webmaster tools": "bing.svg", "crawl4ai": "providers/crawl4ai.png",
};
/** The file under public/logos for a tool or brand name ("ChatGPT", "Search Console"), or undefined. */
export const logoFileOf = (name: string): string | undefined => FILES[name.toLowerCase().replace(/\s*\(.*\)$/, "")];
/** The company's own logo (Company › Brand) for a light background. */
type LogoFields = { logoFile?: string; logoUrl?: string };
export const brandLogoSrc = (b: LogoFields): string | null => (b.logoFile ? `/api/brand/logo?k=${encodeURIComponent(b.logoFile)}` : b.logoUrl && /^https?:\/\//.test(b.logoUrl) ? b.logoUrl : null);
