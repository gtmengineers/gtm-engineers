"use client";
import { useEffect, useState } from "react";
import { usePathname } from "next/navigation";
import { StoreProvider } from "@/lib/store";
import { demoLoaded, loadDemoData } from "@/lib/demo-lazy";
import { isLive } from "@/lib/mode";
import { forget, identify, identified } from "@/lib/analytics";

/** PostHog knows who's signed in (their id and email), so a session can be found by person. The sign-in cookie is
 * httpOnly (security review), so the server says who it is; signed out (401) forgets the last person. */
function WhoIsThis() {
  useEffect(() => {
    if (!isLive()) return;
    let off = false;
    fetch("/api/access/me", { cache: "no-store" }).then(async (r) => {
      if (off) return;
      const j = r.ok ? await r.json().catch(() => null) : null;
      const u = j?.user as { id: string; email?: string; name?: string } | null | undefined;
      if (u?.id) identify(u.id, u.email, u.name);
      else if (r.status === 401 && identified()) forget();
    }).catch(() => { /* analytics never breaks the app */ });
    return () => { off = true; };
  }, []);
  return null;
}

/** A tab left open over a deploy asks for old page files that are gone, and the page goes blank. On that error,
 * reload once to pick up the new build. The time of the last reload is kept for this tab, so it never loops. */
const CHUNK = /ChunkLoadError|Loading (CSS )?chunk [\w-]+ failed|Failed to fetch dynamically imported module|error loading dynamically imported module|Importing a module script failed/i;
const RELOADED = "gtm-chunk-reload";
function ReloadOnStaleBuild() {
  useEffect(() => {
    const reload = () => {
      try {
        const last = Number(sessionStorage.getItem(RELOADED) || 0);
        if (Date.now() - last < 60_000) return;
        sessionStorage.setItem(RELOADED, String(Date.now()));
      } catch { return; }   // no storage, no guard: don't risk a loop
      location.reload();
    };
    const isChunk = (x: unknown) => { const e = x as { name?: string; message?: string } | null; return !!e && (e.name === "ChunkLoadError" || CHUNK.test(String(e.message ?? x))); };
    const onError = (e: Event) => {
      const t = e.target as HTMLElement | null;
      // A page file that failed to load (script or stylesheet from this build).
      if (t && t !== (window as unknown) && (t.tagName === "SCRIPT" || t.tagName === "LINK")) {
        const src = (t as HTMLScriptElement).src || (t as HTMLLinkElement).href || "";
        if (src.includes("/_next/static/")) reload();
        return;
      }
      if (e instanceof ErrorEvent && (isChunk(e.error) || CHUNK.test(e.message))) reload();
    };
    const onRejection = (e: PromiseRejectionEvent) => { if (isChunk(e.reason)) reload(); };
    window.addEventListener("error", onError, true);
    window.addEventListener("unhandledrejection", onRejection);
    return () => { window.removeEventListener("error", onError, true); window.removeEventListener("unhandledrejection", onRejection); };
  }, []);
  return null;
}

/** The made-up demo data is its own page files, fetched only in demo mode. Live renders at once and never asks for
 * them. Demo renders nothing (on the server too, so hydration matches) until they're in, so every store and screen
 * finds the data ready. */
function DemoGate({ children }: { children: React.ReactNode }) {
  const [ready, setReady] = useState(() => isLive() || (typeof window !== "undefined" && demoLoaded()));
  useEffect(() => { if (!ready) void loadDemoData().then(() => setReady(true)); }, [ready]);
  return ready ? <>{children}</> : null;
}

export function Providers({ children }: { children: React.ReactNode }) {
  // The agent screens (/agent) read everything through the data seam (lib/data): no demo gate (a blank first load),
  // no store engine tick and no live poll here; their data modules load per agent and show a skeleton first.
  const agent = /^\/agent(\/|$)/.test(usePathname() ?? "");
  if (agent) return <><ReloadOnStaleBuild /><WhoIsThis />{children}</>;
  return <><ReloadOnStaleBuild /><DemoGate><StoreProvider><WhoIsThis />{children}</StoreProvider></DemoGate></>;
}
