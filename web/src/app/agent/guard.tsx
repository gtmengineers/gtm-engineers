"use client";
import { useLeaveGuard } from "@/components/agent-search/ui";

/** Leaving the agent screens always loads the next page fully (their CSS never mixes with the app's). */
export function AgentGuard() { useLeaveGuard(); return null; }
