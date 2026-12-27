"use client";
import { Suspense } from "react";
import { RepPage } from "@/components/agent-abm/rep";

/** /agent/abm/rep?state=rep-…: the rep's pages from an email or Slack (no login). Phase B moves them to a public route. */
export default function AbmRep() {
  return <Suspense><RepPage /></Suspense>;
}
