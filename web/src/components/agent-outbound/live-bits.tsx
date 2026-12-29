"use client";
import { noAnswer } from "@/lib/no-answer";
import { t, tx } from "@/lib/i18n";
// Shared pieces of Outbound's live panels: reading and writing the old Outbound routes
// (app/api/outbound/*) for a signed-in company, plus the small states every panel shows (loading, a problem, a note).
// Never imported by the demo: only the live panels (live-*.tsx) use these.
import { Skeleton } from "@/components/agent-frame/ui";
import { keepRead, lastRead } from "@/lib/last-read";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { Status } from "@/components/agent-ui/kit";
import { everyVisible } from "@/lib/poll";

/** The sender's name is filled in by the sending tool, from whichever mailbox each email leaves: said in words here,
 *  never in what's sent. */
export const showSender = (x: string | null | undefined) => String(x ?? "").replace(/\{\{sendingAccountFirstName\}\}/g, t("‹your first name›"));

export async function getJson<T>(url: string): Promise<{ ok: true; j: T } | { ok: false; error: string }> {
  const r = await fetch(url, { cache: "no-store" }).catch(() => null);
  const j = await r?.json().catch(() => null);
  return r?.ok ? { ok: true, j: j as T } : { ok: false, error: (j?.error as string) ?? (r ? t("Couldn't load · try again") : noAnswer()) };
}
/** POST (or another method) with a JSON body; the route's own error text on failure. */
export async function send(url: string, body: Record<string, unknown>, method = "POST"): Promise<{ ok: true; j: any } | { ok: false; error: string }> {
  const r = await fetch(url, { method, headers: { "content-type": "application/json" }, body: JSON.stringify(body) }).catch(() => null);
  const j = await r?.json().catch(() => null);
  return r?.ok ? { ok: true, j } : { ok: false, error: (j?.error as string) ?? t("That didn't work. Try again.") };
}
/** One read of a route, with reload; `poll` (ms) reads it again while the tab is visible. */
export function useGet<T>(url: string | null, poll = 0) {
  const [d, setD] = useState<T | null>(() => lastRead<T>(url)); const [err, setErr] = useState("");
  const load = useCallback(async () => { if (!url) return; const r = await getJson<T>(url); if (r.ok) { keepRead(url, r.j); setD(r.j); setErr(""); } else setErr(r.error); }, [url]);
  useEffect(() => { void load(); }, [load]);
  useEffect(() => (poll > 0 ? everyVisible(() => void load(), poll) : undefined), [poll, load]);
  return { d, err, load };
}

/** The one loading look: grey bars, no words. */
export function Loading({ rows = 3 }: { rows?: number }) {
  return <Skeleton rows={rows} />;
}
export function Problem({ text, retry }: { text: string; retry?: () => void }) {
  if (!text) return null;
  return (
    <div role="alert" className="flex flex-wrap items-center gap-2 rounded-2xl bg-background-secondary-default px-3 py-2.5">
      <Status size="sm" tone="amber">{t("Couldn't run")}</Status>
      <span className="min-w-0 flex-1 text-body-2-regular text-text-secondary">{tx(text)}</span>
      {retry && <button type="button" onClick={retry} className="min-h-11 cursor-pointer rounded-lg px-2 text-body-medium text-text-secondary hover:bg-background-secondary-hover lg:min-h-8">{t("Try again")}</button>}
    </div>
  );
}
export function Note({ children }: { children: ReactNode }) { return <p className="px-1 text-body-2-regular text-text-tertiary">{children}</p>; }

export const nf = (n: number | null | undefined) => (Number(n) || 0).toLocaleString("en-US");
export const plural = (n: number, one: string, many = `${one}s`) => `${nf(n)} ${n === 1 ? one : many}`;
export const day = (at?: string | null) => (at ? new Date(at).toLocaleDateString("en-US", { month: "short", day: "numeric" }) : "");
export const when = (at?: string | null) => (at ? new Date(at).toLocaleString("en-US", { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }) : "");
export const pct = (x: number | null | undefined) => `${Math.round((Number(x) || 0) * 1000) / 10}%`;
export const input = "h-10 min-w-0 rounded-xl bg-background-secondary-default px-3 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring max-lg:h-11";
export const area = "min-h-24 w-full min-w-0 rounded-xl bg-background-secondary-default px-3 py-2 text-body-regular text-text-primary outline-none focus:ring-2 focus:ring-border-focus-ring";
/** A uuid (a real table, play, record or reply id), never a demo variant name. */
export const isId = (x?: string) => !!x && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i.test(x);
