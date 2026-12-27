"use client";
// The signed-in person's name, one rule for every place: the name they typed when
// joining (or Google's), else LinkedIn's once connected. Never the "You" placeholder or the start of their email.
import { useEffect, useState } from "react";
import { useGtm } from "@/lib/gtm";

let cached: { name: string; email: string } | null = null;
let asking: Promise<{ name: string; email: string }> | null = null;
/** One /api/account read per tab, shared by every caller. */
function loadMe(): Promise<{ name: string; email: string }> {
  asking ??= fetch("/api/account", { cache: "no-store" }).then((r) => r.json()).then((j) => (cached = { name: String(j.name ?? ""), email: String(j.email ?? "").toLowerCase() }))
    .catch(() => { asking = null; return { name: "", email: "" }; });
  return asking;
}

export function useMyName(): string {
  const g = useGtm();
  const [n, setN] = useState(cached?.name ?? "");
  useEffect(() => { if (cached) return; let on = true; void loadMe().then((m) => { if (on) setN(m.name); }); return () => { on = false; }; }, []);
  const li = g.social.accounts.profile.connected ? g.social.accounts.profile.name : "";
  return ((n && n !== "Owner" ? n : "") || (li && li !== "You" ? li : "")).trim();
}
export const useFirstName = () => useMyName().split(/\s+/)[0] || "";

/** The signed-in person's email (lowercase), "" until known: whose turn a teammate's ask is. */
export function useMyEmail(): string {
  const [e, setE] = useState(cached?.email ?? "");
  useEffect(() => { if (cached) return; let on = true; void loadMe().then((m) => { if (on) setE(m.email); }); return () => { on = false; }; }, []);
  return e;
}
