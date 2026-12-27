"use client";
import { useStore } from "@/lib/store";
import { liveCompany } from "@/components/agent-frame/frame-api";

/** The company's site: the Search workspace's, else the session's. */
export function useSite() {
  const s = useStore();
  return (s.context?.site || liveCompany()?.site || "").replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "");
}
