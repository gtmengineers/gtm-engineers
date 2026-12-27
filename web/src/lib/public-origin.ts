"use client";
// The address to put in links and webhook addresses other people or tools use: the desktop app's public address when it
// has one, else the address this page is on.
import { useEffect, useState } from "react";

let cached: Promise<string | null> | null = null;
const load = () => (cached ??= fetch("/api/public-url", { cache: "no-store" }).then((r) => (r.ok ? r.json() : null)).then((j) => (typeof j?.url === "string" ? j.url : null)).catch(() => null));

export function usePublicOrigin(): string {
  const [o, setO] = useState(() => (typeof location === "undefined" ? "" : location.origin));
  useEffect(() => { let on = true; void load().then((u) => { if (on && u) setO(u); }); return () => { on = false; }; }, []);
  return o;
}
