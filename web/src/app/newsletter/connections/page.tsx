"use client";
// The tools this agent uses, with the same rows, actions and choices as Company › Connections.
import { Shell } from "@/components/shell";
import { Connections } from "@/app/connections/connections-view";

export default function AgentConnections() { return <Shell><Connections agent="newsletter" /></Shell>; }
