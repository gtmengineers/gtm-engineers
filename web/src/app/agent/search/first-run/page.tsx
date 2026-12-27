"use client";
import { Suspense } from "react";
import { FirstRunState } from "@/components/agent-search/scenes/outside";

/** /agent/search/first-run?state=failed|blocked|wallet: the first run's site-read failures (Phase A, demo data). */
export default function Page() { return <Suspense><FirstRunState /></Suspense>; }
