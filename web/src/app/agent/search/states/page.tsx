"use client";
import { Suspense } from "react";
import { SearchStatesIndex } from "@/components/agent-search/scenes/outside";

/** /agent/search/states: every Search screen and state with its address (Phase A review aid, not product). */
export default function Page() { return <Suspense><SearchStatesIndex /></Suspense>; }
