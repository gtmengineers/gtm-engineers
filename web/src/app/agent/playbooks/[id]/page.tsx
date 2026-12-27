"use client";
import { use } from "react";
import { PlaybookIdPage } from "@/components/agent-frame/views-playbooks";

/** /agent/playbooks/<id>: one playbook, its steps, test and switch. */
export default function Page({ params }: { params: Promise<{ id: string }> }) { const { id } = use(params); return <PlaybookIdPage id={id} />; }
