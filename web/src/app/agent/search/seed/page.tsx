"use client";
import { Suspense } from "react";
import { SeedWorkspace } from "@/components/agent-search/scenes/seed";

/** /agent/search/seed[?bare=1]: builds the gallery's demo workspace (Phase A review aid, demo only, not product). */
export default function Page() { return <Suspense><SeedWorkspace /></Suspense>; }
