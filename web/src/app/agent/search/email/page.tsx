"use client";
import { Suspense } from "react";
import { EmailPreview } from "@/components/agent-search/scenes/outside";

/** /agent/search/email?kind=needs|teammate|digest|push: what Search sends (Phase A previews on demo data). */
export default function Page() { return <Suspense><EmailPreview /></Suspense>; }
