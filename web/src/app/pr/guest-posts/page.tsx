"use client";
// PR › Guest posts: sites that take guest posts, the pitch, the draft and the link back.
import { PrPage } from "@/components/pr-ui";
import { DemoGuestPosts, LiveGuestPosts } from "@/components/pr-guest-posts";

export default function GuestPostsPage() { return <PrPage title="Guest posts" live={<LiveGuestPosts />}><DemoGuestPosts /></PrPage>; }
