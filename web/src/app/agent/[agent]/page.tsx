"use client";
import { use, Suspense } from "react";
import { FrameApp } from "@/components/agent-frame/app";
import { agentOf, type AgentKey } from "@/components/agent-frame/registry";
import { CustomAgentApp } from "@/components/agent-frame/custom-app";

/** /agent/<agent>: every agent that doesn't have its own chat yet (Search has /agent/search). Chief of staff too. */
export default function AgentPage({ params }: { params: Promise<{ agent: string }> }) {
  const { agent } = use(params);
  const a = agentOf(agent);
  // Any other id is an agent added from a skill, whatever its id looks like: "x-<name>" in the demo (kept in this
  // browser), "ca-…" from the server. CustomAgentApp says "No agent called that." when the list hasn't one.
  if (!a) return <Suspense><CustomAgentApp id={agent} /></Suspense>;
  return <Suspense><FrameApp agent={a.key as AgentKey} /></Suspense>;
}
