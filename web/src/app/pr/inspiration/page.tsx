"use client";
// Redirects old PR Inspiration links to Swipe files.
import { useEffect } from "react";
import { useRouter } from "next/navigation";

export default function Inspiration() {
  const router = useRouter();
  useEffect(() => {
    const q = new URLSearchParams(window.location.search); q.set("tab", "pr");
    router.replace(`/swipe?${q}${window.location.hash}`);
  }, [router]);
  return null;
}
