"use client";
// Opens Posts on the Schedule tab (keeps /social/schedule working).
import { AgentPage } from "@/components/gtm-ui";
import { PostsPage } from "../posts-view";

export default function Schedule() { return <AgentPage agent="social"><PostsPage tab="schedule" /></AgentPage>; }
