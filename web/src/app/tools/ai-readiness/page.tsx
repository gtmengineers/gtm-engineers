"use client";
// Tools › AI readiness: can AI search and agents find and read your site? See components/ai-readiness.tsx.
import { AiReadiness } from "@/components/ai-readiness";
import { Shell } from "@/components/shell";
import { AI_TABS, SubTabs } from "@/components/sub-tabs";

export default function ToolAiReadiness() {
  return <Shell><AiReadiness tabs={<SubTabs items={AI_TABS} />} /></Shell>;
}
