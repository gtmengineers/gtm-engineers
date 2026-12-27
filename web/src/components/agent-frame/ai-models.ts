"use client";
// The model menu's choices:
//   · in the Mac app: every AI found on the Mac (desktop/engines.js: Claude Code, Codex, Antigravity or Gemini CLI,
//     OpenCode, a pasted OpenRouter key) with their models;
//   · in the browser: the company AI's Claude models (the server's key);
//   · the demo: what a Mac with Claude Code and Codex would offer.
// "Auto" (the default) picks per job: deep (plans, playbooks, writing), everyday (chat, asks), quick (lookups).
// The pick is kept on this device.
import { DEMO_AIS } from "@/lib/data/demo/mac-ais";
import { useEffect, useState } from "react";
import { isLive } from "@/lib/data/api";
import { msg, t } from "@/lib/i18n";

export type Tier = "deep" | "everyday" | "quick";
export type MacModel = { id: string; name: string; tier: Tier };
export type MacAi = { id: string; name: string; kind: "cli" | "local" | "key"; installed: boolean; signedIn: boolean; line: string; version?: string; models: MacModel[] };
export type AskOut = { text: string; by: string; kind: Tier; note?: string };
export type DesktopAi = {
  list(force?: boolean): Promise<MacAi[]>; login(id: string): Promise<unknown>; install(id: string): Promise<unknown>;
  setKey(id: string, key: string): Promise<MacAi | undefined>; removeKey(id: string): Promise<unknown>;
  /** The Rust desktop app: the menu's pick, kept on the computer, is what its server writes with. */
  setChoice?(choice: string): Promise<unknown>;
  ask(prompt: string, opts: { choice?: string; kind?: Tier }, onEvent?: (e: unknown) => void): Promise<AskOut>;
};
/** asksOnServer: the app's server already writes with this computer's AI and our tools (the Rust desktop app), so the
 *  chat asks there rather than from the page. */
export type Desktop = { isDesktop: true; asksOnServer?: boolean; ai?: DesktopAi; startAtLogin?(on?: boolean): Promise<{ on: boolean }>; claude: { status(): Promise<{ installed: boolean; signedIn: boolean }>; ask(prompt: string, onEvent?: (e: unknown) => void): Promise<string> } };
export const desktop = (): Desktop | null => (typeof window !== "undefined" ? ((window as unknown as { gtmDesktop?: Desktop }).gtmDesktop ?? null) : null);

export const TIER_NAME: Record<Tier, string> = { deep: msg("Deep work"), everyday: msg("Everyday"), quick: msg("Quick") };
export const TIER_HINT: Record<Tier, string> = { deep: msg("Plans, playbooks, writing"), everyday: msg("Chat and asks"), quick: msg("Lookups and checks") };

/** What kind of job an ask is, from its words (the same rule as the Mac app's, desktop/engines.js jobKind). */
export function jobKind(text: string): Tier {
  const t = String(text || "").trim();
  if (t.length > 500 || /\b(write|draft|rewrite|plan|playbook|strategy|research|analy[sz]e|compare|campaign|outline|brief|report|sequence|landing page|blog|post|proposal|audit)\b/i.test(t)) return "deep";
  if (t.length < 160 && /^(explain|define|what (is|are|does)|what's|in (one|two|a few) (sentences?|words))\b/i.test(t) && !/\b(my|our|we|us)\b/i.test(t)) return "quick";
  if (t.length < 90 && /^(how many|what('s| is) (the )?(status|count|total)|status|list|show( me)?|is |are |did |when |who |which )/i.test(t)) return "quick";
  return "everyday";
}

/** The browser's choices: the company AI's Claude models (server key). Ids are what chief.ask takes. */
export const SERVER_AI: MacAi = { id: "company", name: msg("Company AI"), kind: "key", installed: true, signedIn: true, line: msg("Your company's Claude key"),
  models: [{ id: "claude-opus-5-5", name: "Claude Opus 5.5", tier: "deep" }, { id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5", tier: "everyday" }, { id: "claude-haiku-5-5", name: "Claude Haiku 5.5", tier: "quick" }] };

/** The demo's Mac: Claude Code and Codex signed in, the rest found or not, so every state shows. */

export const INSTALL: Record<string, string> = { claude: "https://claude.ai/download", codex: "https://chatgpt.com/download", gemini: "https://antigravity.google/download",
  opencode: "https://opencode.ai/docs/", openrouter: "https://openrouter.ai/settings/keys" };

/** Where the menu's choices come from here: the Mac, the company AI, or the demo. */
export const aiSource = (): "mac" | "server" | "demo" => (desktop()?.ai ? "mac" : isLive("frame.session") ? "server" : "demo");

const KEY = "gtm-model";
const listeners = new Set<(v: string) => void>();
export const getChoice = (): string => (typeof window === "undefined" ? "auto" : window.localStorage.getItem(`${KEY}:${aiSource()}`) || "auto");
export function setChoice(v: string) { window.localStorage.setItem(`${KEY}:${aiSource()}`, v); void desktop()?.ai?.setChoice?.(v).catch(() => {}); for (const f of listeners) f(v); }

/** The AIs here, the current pick, and the label the menu shows. */
export function useAis(): { ais: MacAi[]; choice: string; setChoice: (v: string) => void; label: string; refresh: () => void; source: "mac" | "server" | "demo"; loading: boolean } {
  const source = aiSource();
  const [ais, setAis] = useState<MacAi[]>(source === "server" ? [SERVER_AI] : source === "demo" ? DEMO_AIS : []);
  const [choice, setC] = useState("auto");
  const [n, setN] = useState(0);
  const [loading, setLoading] = useState(source === "mac");
  // In the desktop app the computer keeps the pick too (its server writes with it): this page's pick goes there.
  useEffect(() => { const c = getChoice(); setC(c); void desktop()?.ai?.setChoice?.(c).catch(() => {}); const f = (v: string) => setC(v); listeners.add(f); return () => { listeners.delete(f); }; }, []);
  useEffect(() => { const d = desktop(); if (d?.ai) { setLoading(true); void d.ai.list(n > 0).then(setAis).catch(() => {}).finally(() => setLoading(false)); } }, [n]);
  const ready = ais.filter((a) => a.installed && a.signedIn);
  const [eid, ...rest] = choice.split(":"); const mid = rest.join(":");
  const picked = ready.find((a) => a.id === eid)?.models.find((m) => m.id === mid);
  return { ais, choice: picked ? choice : "auto", setChoice, label: picked ? picked.name : t("Auto"), refresh: () => setN((x) => x + 1), source, loading };
}

const ORDER: Record<Tier, string[]> = { deep: ["claude", "codex", "gemini", "opencode", "openrouter", "company"], everyday: ["claude", "codex", "gemini", "opencode", "openrouter", "company"], quick: ["claude", "codex", "gemini", "opencode", "openrouter", "company"] };
/** Auto's pick for a kind of job from the AIs here (the Mac app's own rule, desktop/engines.js plan). */
export function autoPick(ais: MacAi[], tier: Tier): string {
  const ready = ais.filter((a) => a.installed && a.signedIn && a.models.length);
  for (const id of ORDER[tier]) {
    const a = ready.find((x) => x.id === id); if (!a) continue;
    const m = a.models.find((x) => x.tier === tier) ?? (tier === "quick" ? a.models[a.models.length - 1] : a.models[0]);
    if (m) return a.id === "company" ? m.name : `${a.name} · ${m.name}`;
  }
  return t("Nothing set up yet");
}
