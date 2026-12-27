"use client";
import { Suspense } from "react";
import { OutboundApp } from "@/components/agent-outbound/app";

/** /agent/outbound: the Outbound agent, chat first, on demo data (Phase A). ?state=<scene> opens any state; /agent/outbound/states lists them. */
export default function OutboundPage() {
  return <Suspense><OutboundApp /></Suspense>;
}
