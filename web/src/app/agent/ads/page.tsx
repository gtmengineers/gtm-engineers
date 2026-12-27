"use client";
import { Suspense } from "react";
import { MediaApp } from "../linkedin/_shared/app";
import { adsSpec } from "./_ui/spec";

/** /agent/ads: Ads' chat-first screens on demo data; ?state=<id> opens any state (see phase-a/screens-media.md). */
export default function AdsPage() {
  return <Suspense><MediaApp spec={adsSpec} /></Suspense>;
}
