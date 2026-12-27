"use client";
import { Suspense } from "react";
import { MediaApp } from "../linkedin/_shared/app";
import { newsletterSpec } from "./_ui/spec";

/** /agent/newsletter: Newsletter's chat-first screens on demo data; ?state=<id> opens any state (see phase-a/screens-media.md). */
export default function NewsletterPage() {
  return <Suspense><MediaApp spec={newsletterSpec} /></Suspense>;
}
