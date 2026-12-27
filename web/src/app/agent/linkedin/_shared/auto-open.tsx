"use client";
// Opens an artifact when a started flow posts its first card (e.g. Write a post opens the Post beside the chat). Once.
import { useEffect, useRef } from "react";
import { useFrame } from "@/components/agent-ui/kit";

export function AutoOpen({ id, expand }: { id: string; expand?: boolean }) {
  const { openArtifact } = useFrame();
  const fn = useRef(openArtifact); fn.current = openArtifact;
  const fired = useRef(false);
  useEffect(() => {
    const t = setTimeout(() => { if (fired.current) return; fired.current = true; fn.current(id, expand ? { expand: true } : undefined); }, 250); // ui-timer: open the panel once the message has drawn
    return () => clearTimeout(t);
  }, [id, expand]);
  return null;
}
