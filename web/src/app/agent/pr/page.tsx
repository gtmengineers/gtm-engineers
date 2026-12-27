"use client";
import { Suspense } from "react";
import { MediaApp } from "../linkedin/_shared/app";
import { prSpec } from "./_ui/spec";

/** /agent/pr: PR & Media's chat-first screens on demo data; ?state=<id> opens any state (see phase-a/screens-media.md). */
export default function PrPage() {
  return <Suspense><MediaApp spec={prSpec} /></Suspense>;
}
