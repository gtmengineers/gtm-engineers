"use client";
import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { useLoaded, useStore } from "@/lib/store";
import { newSearchOn } from "@/lib/new-search";

// The front door: the chat-first app opens on /agent, where Chief of staff runs a new company's first questions (UI audit
// 23 Dec: a finished company kept landing on the /agent/start recap).
export default function Root() {
  const s = useStore(); const router = useRouter(); const loaded = useLoaded();
  useEffect(() => { if (loaded) { const on = newSearchOn(s); router.replace(on ? "/agent" : s.setup !== "done" ? "/start" : "/home"); } }, [loaded, s.setup, s.newSearch, router]);   // the front door goes straight to the new app
  return null;
}
