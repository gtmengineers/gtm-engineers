"use client";
import { use, Suspense } from "react";
import { TeamChatApp } from "@/components/agent-frame/team-chat";

/** /agent/chat/<id>: a team chat (people and agents in one thread). ?open=members | thread:<msg>, ?state=empty|mention|asked. */
export default function TeamChatPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = use(params);
  return <Suspense><TeamChatApp id={id} /></Suspense>;
}
