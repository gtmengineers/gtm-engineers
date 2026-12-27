"use client";
import { Suspense } from "react";
import { SharePage } from "@/components/agent-search/scenes/outside";

/** /agent/search/share/<id>: a draft shared for comments without an account (Phase A; Phase B moves it to /share/<id>). */
export default function Page() { return <Suspense><SharePage /></Suspense>; }
