"use client";
// More tools for Search & AI: keywords, SERPs, backlinks and AI answers.
import { Suspense } from "react";
import { AgentToolsPage } from "@/components/agent-tools";

export default function Page() { return <Suspense><AgentToolsPage agent="search" /></Suspense>; }
