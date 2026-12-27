"use client";
// Workspace › Connections. The view lives in connections-view.tsx so each agent can show its own.
import { Shell } from "@/components/shell";
import { Connections } from "./connections-view";

export default function ConnectionsPage() { return <Shell><Connections /></Shell>; }
