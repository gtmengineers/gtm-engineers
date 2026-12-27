"use client";
import { Suspense } from "react";
import { MediaApp } from "./_shared/app";
import { linkedinSpec } from "./_ui/spec";

/** /agent/linkedin: LinkedIn's chat-first screens on demo data; ?state=<id> opens any state (see phase-a/screens-media.md). */
export default function LinkedInPage() {
  return <Suspense><MediaApp spec={linkedinSpec} /></Suspense>;
}
