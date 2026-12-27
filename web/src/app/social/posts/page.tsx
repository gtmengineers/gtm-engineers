"use client";
// LinkedIn › Posts: Drafts and Schedule together, Write a post as the button. ?tab=schedule opens the calendar.
import { Suspense } from "react";
import { useSearchParams } from "next/navigation";
import { AgentPage } from "@/components/gtm-ui";
import { PostsPage } from "../posts-view";

export default function Posts() { return <AgentPage agent="social"><Suspense><Body /></Suspense></AgentPage>; }
function Body() { const tab = useSearchParams().get("tab") === "schedule" ? "schedule" : "drafts"; return <PostsPage key={tab} tab={tab} />; }
