"use client";
import { Suspense } from "react";
import { MediaApp } from "../linkedin/_shared/app";
import { creativesSpec } from "./_ui/spec";

/** /agent/creatives: Creatives' chat-first screens on demo data; ?state=<id> opens any state (phase-a/screens-media.md). */
export default function CreativesPage() {
  return <Suspense><MediaApp spec={creativesSpec} /></Suspense>;
}
