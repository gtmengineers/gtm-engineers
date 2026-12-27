"use client";
// More tools for social: its data jobs, named by what they do.
import { Suspense } from "react";
import { AgentToolsPage } from "@/components/agent-tools";

export default function Page() { return <Suspense><AgentToolsPage agent="social" /></Suspense>; }
