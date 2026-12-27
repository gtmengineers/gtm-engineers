"use client";
import { Suspense } from "react";
import { FrameApp } from "@/components/agent-frame/app";

/** /agent: Chief of staff, the app's Home (frame Q2). Phones show the agents list first; ?state=<scene> opens any state. */
export default function AgentHome() {
  return <Suspense><FrameApp agent="chief" home /></Suspense>;
}
