"use client";
// The sidebar's Work: the whole team's, from every agent. Its number counts everybody's work, and on another agent it
// opened that agent's own list, often empty.
import { useRouter } from "next/navigation";

export function useOpenWork(): () => void {
  const router = useRouter();
  return () => {
    const at = window.location.pathname.replace(/\/$/, "");
    if (at !== "/agent" && at !== "/agent/chief") { router.push("/agent/chief?view=work"); return; }
    const u = new URL(window.location.href);
    u.searchParams.set("view", "work");
    for (const k of ["open", "on", "x", "profile"]) u.searchParams.delete(k);
    window.history.pushState(null, "", u.pathname + u.search);
  };
}
