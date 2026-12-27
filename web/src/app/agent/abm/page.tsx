"use client";
import { Suspense } from "react";
import { AbmApp } from "@/components/agent-abm/app";

/** /agent/abm: ABM in the chat-first frame (Phase A, demo data). ?state=<scene> opens any state in phase-a/abm/flows.md. */
export default function AbmPage() {
  return <Suspense><AbmApp /></Suspense>;
}
