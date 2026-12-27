"use client";
import { Suspense } from "react";
import { SearchAgentApp } from "@/components/agent-search/app";

/** /agent/search: the Search & AI answers agent, chat first. ?open=work,page:<id> opens artifacts on the right. */
export default function SearchAgentPage() {
  return <Suspense><SearchAgentApp /></Suspense>;
}
