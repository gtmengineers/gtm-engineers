"use client";
// What's open on the right, kept in the address (?open=work,results&on=results&x=1&profile=1), shared by every agent's
// frame. Also `?theme=dark` (shows dark without saving it) and `?state=<scene>` (scenes.ts).
import { useSearchParams } from "next/navigation";
import { useEffect, useState } from "react";
import type { FrameState } from "@/components/agent-ui/kit";

export function useFrameUrl(): [FrameState, (n: FrameState, how?: "push" | "replace") => void] {
  const sp = useSearchParams();
  const [, rerender] = useState(0);
  useEffect(() => { const f = () => rerender((n) => n + 1); window.addEventListener("popstate", f); return () => window.removeEventListener("popstate", f); }, []);
  const state: FrameState = {
    open: (sp?.get("open") ?? "").split(",").filter(Boolean),
    active: sp?.get("on") ?? undefined,
    expanded: sp?.get("x") === "1",
    profile: sp?.get("profile") === "1",
  };
  const set = (n: FrameState, how: "push" | "replace" = "replace") => {
    const u = new URL(window.location.href);
    const put = (k: string, v?: string) => (v ? u.searchParams.set(k, v) : u.searchParams.delete(k));
    put("open", n.open.join(",")); put("on", n.open.length > 1 ? n.active : undefined); put("x", n.expanded && n.open.length ? "1" : undefined); put("profile", n.profile ? "1" : undefined);
    const href = u.pathname + (u.searchParams.toString() ? `?${u.searchParams.toString().replace(/%2C/g, ",").replace(/%3A/g, ":")}` : "");
    if (how === "push") window.history.pushState(null, "", href); else window.history.replaceState(null, "", href);
  };
  return [state, set];
}

/** `?theme=dark|light` shows that theme for this page view only (screenshots, demos); nothing is saved. */
export function useThemeParam() {
  const sp = useSearchParams();
  const t = sp?.get("theme");
  useEffect(() => {
    if (t === "dark") document.documentElement.setAttribute("data-theme", "dark");
    else if (t === "light") document.documentElement.removeAttribute("data-theme");
  }, [t]);
}
