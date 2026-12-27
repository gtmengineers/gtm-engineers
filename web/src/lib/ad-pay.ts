"use client";
// Two ways to pay for AI ads. Wallet: our gateway at cost, held before the run. Own account: the customer's fal or
// Higgsfield key, kept sealed on the server; nothing is charged here. Used by Make an ad and Recreate a video ad.
import { useCallback, useEffect, useState } from "react";
import { charge, refundCharge } from "@/components/credits";

export type GenProvider = "fal" | "higgsfield";
export type Pay = "credits" | GenProvider;
/** dataKey: the company's data key makes pictures and videos too, when there is no own key. */
export type KeyStatus = { keys: Partial<Record<GenProvider, { last4: string; at: string }>>; pay: Pay; dataKey?: boolean };
export const PROVIDER_NAME: Record<GenProvider, string> = { fal: "fal", higgsfield: "Higgsfield" };

let cache: KeyStatus | null = null; const subs = new Set<(s: KeyStatus) => void>();
const publish = (s: KeyStatus) => { cache = s; subs.forEach((f) => f(s)); };
async function call(method: string, body?: object, qs = ""): Promise<KeyStatus> {
  const r = await fetch(`/api/ads/keys${qs}`, { method, headers: body ? { "content-type": "application/json" } : undefined, body: body ? JSON.stringify(body) : undefined });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || "Something went wrong");
  publish(j as KeyStatus); return j as KeyStatus;
}

/** Which own accounts are connected (last 4 only) and the default way to pay; with the actions that change them. */
export function useGenKeys() {
  const [s, setS] = useState<KeyStatus | null>(cache);
  useEffect(() => { subs.add(setS); if (!cache) void call("GET").catch(() => publish({ keys: {}, pay: "credits" })); return () => { subs.delete(setS); }; }, []);
  return {
    status: s,
    connect: useCallback((provider: GenProvider, key: string) => call("POST", { provider, key }), []),
    remove: useCallback((provider: GenProvider) => call("DELETE", undefined, `?provider=${provider}`), []),
    setDefault: useCallback((pay: Pay) => call("PATCH", { pay }), []),
  };
}

export type PayResult = { ok: true; pay: Pay; chargeId?: string } | { ok: false; message: string };
/** Pay for one AI run before starting it. Credits are held now (refund with refundPay if the run fails); an own account
 *  is paid by the customer's provider, so nothing is charged here. */
export async function payFor(o: { action: string; units: number; pay: Pay; ref?: string }): Promise<PayResult> {
  if (o.pay !== "credits") return { ok: true, pay: o.pay };
  const c = await charge(o.action, { units: o.units, settle: true, ref: o.ref ?? "ad" });
  return c.ok ? { ok: true, pay: "credits", chargeId: c.id } : { ok: false, message: c.message };
}
export async function refundPay(r: PayResult | null | undefined) { if (r && r.ok && r.chargeId) await refundCharge(r.chargeId); }

/** The last known key status, for code that isn't a component (lib/connections.ts); mount useGenKeys to load it. */
export const genKeysNow = (): KeyStatus | null => cache;
/** Loads the key status once (for flows that start outside a screen that shows it). */
export const loadGenKeys = async (): Promise<KeyStatus | null> => cache ?? (await call("GET").catch(() => null));
export async function removeGenKeys() { const s = cache ?? (await call("GET")); for (const p of Object.keys(s.keys) as GenProvider[]) await call("DELETE", undefined, `?provider=${p}`); }
