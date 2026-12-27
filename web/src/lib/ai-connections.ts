"use client";
import { everyVisible } from "@/lib/poll";
// The signed-in person's own AI: Claude and/or ChatGPT. Live: the server (/api/ai) on their Fly Sprite.
// Demo: simulated here (signing in, connected, a disconnect to try "Reconnect"), mirrored into the store's
// connections.claude flag so the rest of the demo (drafts waiting for Claude) behaves the same.
import { useCallback, useEffect, useState } from "react";
import { act } from "@/lib/store";
import { isLive } from "@/lib/mode";

export type Provider = "claude" | "chatgpt";
export type AiStatus = "not_connected" | "signing_in" | "connected" | "disconnected" | "error";
export type AiRow = { provider: Provider; status: AiStatus; plan: string | null; account: string | null; login_url: string | null; login_code: string | null; connected_at: string | null; last_ok_at: string | null; last_error: string | null };
/** The person's own API key. Only the last 4 characters ever reach the browser. */
export type KeyProvider = "anthropic" | "openai" | "openrouter";
export type KeyView = { provider: KeyProvider; hint: string; model: string; added_at: string; last_ok_at: string | null; last_error: string | null };
export type Model = { id: string; name: string };
/** writer "key": the person's API key writes. */
export type AiView = { ready: boolean; claude: AiRow; chatgpt: AiRow; prefer: Provider; writer: Provider | "key" | null; waiting: boolean; key: KeyView | null };

export const KEY_NAME: Record<KeyProvider, string> = { anthropic: "Anthropic", openai: "OpenAI", openrouter: "OpenRouter" };
/** Where each provider hands out keys. */
export const KEY_PAGE: Record<KeyProvider, string> = { anthropic: "https://platform.claude.com/settings/keys", openai: "https://platform.openai.com/api-keys", openrouter: "https://openrouter.ai/settings/keys" };

export const AI_NAME: Record<Provider, string> = { claude: "Claude", chatgpt: "ChatGPT" };
export const AI_PLAN: Record<Provider, string> = { claude: "Claude Pro or Max", chatgpt: "ChatGPT Plus or Pro" };

const blank = (p: Provider): AiRow => ({ provider: p, status: "not_connected", plan: null, account: null, login_url: null, login_code: null, connected_at: null, last_ok_at: null, last_error: null });

/** Who writes: the preferred AI if connected, else the other one, else nobody (work waits). Same rule as the server. */
export function chooseWriter(v: { claude: { status: AiStatus }; chatgpt: { status: AiStatus } }, prefer: Provider): Provider | null {
  const other: Provider = prefer === "claude" ? "chatgpt" : "claude";
  if (v[prefer].status === "connected") return prefer;
  if (v[other].status === "connected") return other;
  return null;
}

// ---- demo simulation (localStorage, per browser) -----------------------------------------------------------------
const KEY = "gtm-ai-demo-v1";
type Demo = { claude: AiRow; chatgpt: AiRow; prefer: Provider; key?: KeyView | null };
const listeners = new Set<() => void>();
function readDemo(): Demo {
  try { const j = JSON.parse(localStorage.getItem(KEY) ?? "null"); if (j?.claude && j?.chatgpt) return j; } catch { /* first visit */ }
  return { claude: blank("claude"), chatgpt: blank("chatgpt"), prefer: "claude" };
}
function writeDemo(d: Demo) {
  try { localStorage.setItem(KEY, JSON.stringify(d)); } catch { /* private window */ }
  // Keep the demo store's "a writer is connected" flag in step, so held drafts wait or resume like in live.
  act.connect("claude", chooseWriter(d, d.prefer) !== null || !!d.key);
  listeners.forEach((f) => f());
}
const demoView = (d: Demo): AiView => {
  const writer = d.key ? "key" as const : chooseWriter(d, d.prefer);
  return { ready: true, ...d, key: d.key ?? null, writer, waiting: !writer && (d.claude.status === "disconnected" || d.chatgpt.status === "disconnected") };
};
const now = () => new Date().toISOString();
const DEMO_MODELS: Record<KeyProvider, Model[]> = {
  anthropic: [{ id: "claude-sonnet-5-5", name: "Claude Sonnet 5.5" }, { id: "claude-opus-5-5", name: "Claude Opus 5.5" }, { id: "claude-haiku-5-5", name: "Claude Haiku 5.5" }],
  openai: [{ id: "gpt-5", name: "gpt-5" }, { id: "gpt-5-mini", name: "gpt-5-mini" }],
  openrouter: [{ id: "anthropic/claude-sonnet-5.5", name: "Anthropic: Claude Sonnet 5.5" }, { id: "openai/gpt-5", name: "OpenAI: GPT-5" }],
};

/** Demo menu: pretend the writer signed out (to see "Reconnect" and drafts waiting). */
export function demoDisconnect() {
  const d = readDemo();
  const w = chooseWriter(d, d.prefer) ?? "claude";
  d[w] = { ...d[w], status: "disconnected", last_error: "Signed out" };
  writeDemo(d);
}

// ---- the hook --------------------------------------------------------------------------------------------------

let cache: AiView | null = null;

export async function aiStatus(): Promise<AiView> {
  if (!isLive()) return (cache = demoView(readDemo()));
  const r = await fetch("/api/ai", { cache: "no-store" });
  if (!r.ok) throw new Error("Couldn't load your AI");
  return (cache = await r.json());
}

/**
 * Who writes right now, synchronously (the store's tick reads it in live mode to keep "drafts wait for your AI" honest).
 * Backed by the last status fetched; refreshed every minute in the browser.
 */
/** Both providers' last known status (Connections shows Claude and ChatGPT together). */
export function aiCachedView(): AiView | null { return isLive() ? (cache ?? null) : demoView(readDemo()); }
export function aiWriter(): Provider | "key" | null {
  if (!isLive()) { const d = readDemo(); return d.key ? "key" : chooseWriter(d, d.prefer); }
  return cache?.writer ?? null;
}
if (typeof window !== "undefined" && isLive()) {
  const tick = () => aiStatus().then(() => listeners.forEach((f) => f())).catch(() => { /* keep the last known state */ });
  setTimeout(tick, 0);
  // Only while the tab is visible (checked again as soon as it's shown).
  everyVisible(tick, 120_000);
}

async function post(body: Record<string, unknown>) {
  const r = await fetch("/api/ai", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error ?? "Something went wrong · try again");
  return j;
}

export function useAI() {
  const [v, setV] = useState<AiView | null>(null);
  const [err, setErr] = useState("");
  const load = useCallback(() => { aiStatus().then((x) => { setV(x); setErr(""); }).catch((e) => setErr(String(e.message ?? e))); }, []);
  useEffect(() => { load(); listeners.add(load); return () => { listeners.delete(load); }; }, [load]);
  // While someone is signing in, check every 3 seconds until it's done.
  const signing = v && (v.claude.status === "signing_in" || v.chatgpt.status === "signing_in");
  useEffect(() => {
    if (!signing || !isLive()) return;
    return everyVisible(async () => {
      for (const p of ["claude", "chatgpt"] as Provider[]) if (v![p].status === "signing_in") { try { await post({ action: "check", provider: p }); } catch { /* keep polling */ } }
      load();
    }, 3000);
  }, [signing, v, load]);

  const run = async (f: () => Promise<unknown>) => { setErr(""); try { await f(); } catch (e) { setErr(String((e as Error).message)); } load(); };

  return {
    view: v, error: err, reload: load,
    connect: (p: Provider) => run(async () => {
      // Show "Setting up…" the moment it's clicked; the server answers at once and sets up in the background.
      if (isLive()) { setV((x) => x && { ...x, [p]: { ...x[p], status: "signing_in", login_url: null, login_code: null, last_error: null } }); await post({ action: "start", provider: p }); return; }
      const d = readDemo(); d[p] = { ...d[p], status: "signing_in", login_url: "https://example.com/sign-in", login_code: p === "chatgpt" ? "K7QM-3XRP" : null, last_error: null }; writeDemo(d);
      // The demo "signs in" after a moment, as if the person finished in the other tab.
      setTimeout(() => { const e = readDemo(); if (e[p].status !== "signing_in") return; e[p] = { ...blank(p), status: "connected", account: "you@fernway.io", plan: p === "claude" ? "Claude Max" : "ChatGPT Plus", connected_at: now(), last_ok_at: now() }; writeDemo(e); }, 2500);
    }),
    submitCode: (code: string) => run(async () => { if (isLive()) await post({ action: "code", code }); }),
    submitToken: (token: string) => run(async () => {
      if (isLive()) { const j = await post({ action: "token", token }); if (!j.ok) throw new Error(j.reason ?? "That token didn't work · run claude setup-token again"); return; }
      const d = readDemo(); d.claude = { ...blank("claude"), status: "connected", account: "you@fernway.io", plan: "Claude Max", connected_at: now(), last_ok_at: now() }; writeDemo(d);
    }),
    // Cancel stops only the sign-in; a key that worked before Reconnect stays. Disconnect deletes it.
    cancel: (p: Provider) => run(async () => { if (isLive()) await post({ action: "cancel", provider: p }); else { const d = readDemo(); d[p] = blank(p); writeDemo(d); } }),
    disconnect: (p: Provider) => run(async () => { if (isLive()) await post({ action: "logout", provider: p }); else { const d = readDemo(); d[p] = blank(p); writeDemo(d); } }),
    prefer: (p: Provider) => run(async () => { if (isLive()) await post({ action: "prefer", provider: p }); else { const d = readDemo(); d.prefer = p; writeDemo(d); } }),
    // ---- API key. These throw, so the key form can show the problem next to the field.
    saveKey: async (provider: KeyProvider, key: string): Promise<{ models: Model[]; model: string }> => {
      setErr("");
      if (!isLive()) {
        const models = DEMO_MODELS[provider]; const d = readDemo();
        d.key = { provider, hint: key.trim().slice(-4), model: models[0]!.id, added_at: now(), last_ok_at: now(), last_error: null }; writeDemo(d);
        return { models, model: models[0]!.id };
      }
      const j = await post({ action: "key_save", provider, key }); load(); return j;
    },
    keyModels: async (): Promise<{ models: Model[]; model: string } | null> => {
      if (!isLive()) { const d = readDemo(); return d.key ? { models: DEMO_MODELS[d.key.provider], model: d.key.model } : null; }
      return post({ action: "key_models" });
    },
    setModel: (model: string) => run(async () => { if (isLive()) await post({ action: "key_model", model }); else { const d = readDemo(); if (d.key) d.key.model = model; writeDemo(d); } }),
    removeKey: () => run(async () => { if (isLive()) await post({ action: "key_remove" }); else { const d = readDemo(); d.key = null; writeDemo(d); } }),
  };
}
