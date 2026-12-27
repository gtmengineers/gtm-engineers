"use client";
import { useEffect, useState } from "react";
import { safeNext } from "@/lib/safe-next";

/** Invite emails (and older links) sign in with tokens after a # in the address. The tokens go to the server
 * (app/api/access/session), which sets the httpOnly sign-in cookie, then /auth/callback does the approval check.
 * Used here and on /signin.
 */
export function useHashSession() {
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const h = new URLSearchParams(window.location.hash.slice(1));
    const at = h.get("access_token"), rt = h.get("refresh_token");
    if (!at || !rt) return;
    setBusy(true);
    // The tokens leave the address bar at once (history, screenshots).
    history.replaceState(null, "", window.location.pathname + window.location.search);
    const next = safeNext(new URLSearchParams(window.location.search).get("next"));
    fetch("/api/access/session", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ access_token: at, refresh_token: rt, next }) })
      .then(async (r) => { const j = await r.json().catch(() => ({})); window.location.replace(r.ok && typeof j.next === "string" ? j.next : "/signin?e=link"); })
      .catch(() => window.location.replace("/signin?e=link"));
  }, []);
  return busy;
}
