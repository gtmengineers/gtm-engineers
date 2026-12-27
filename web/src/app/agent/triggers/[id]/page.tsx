"use client";
import { use } from "react";
import { TriggerIdPage } from "@/components/agent-frame/views-playbooks";

/** /agent/triggers/<id> (or /new): an agent's trigger, "when something happens, ask an agent" (step 6). */
export default function Page({ params }: { params: Promise<{ id: string }> }) { const { id } = use(params); return <TriggerIdPage id={id} />; }
