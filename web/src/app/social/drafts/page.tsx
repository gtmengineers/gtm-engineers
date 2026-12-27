"use client";
// Opens Posts on the Drafts tab (keeps /social/drafts working).
import { AgentPage } from "@/components/gtm-ui";
import { PostsPage } from "../posts-view";

export default function Drafts() { return <AgentPage agent="social"><PostsPage tab="drafts" /></AgentPage>; }
