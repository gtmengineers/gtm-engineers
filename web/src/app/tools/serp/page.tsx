"use client";
// Tools › SERP Analyzer: what the top 10 for one search have in common, one factor at a time. Live reads the real
// top 10 (/api/search/serp); the demo makes its numbers from the keyword.
import { AnalyzeSearch } from "@/components/audit-tools";
import { Shell } from "@/components/shell";
import { PageHeader } from "@/components/ui";

export default function ToolSerp() {
  return <Shell><PageHeader title="SERP analyzer" sub="The top 10, factor by factor" /><AnalyzeSearch /></Shell>;
}
