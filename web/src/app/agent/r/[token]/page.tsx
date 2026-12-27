"use client";
import { Suspense } from "react";
import { SharePage } from "@/components/agent-frame/outside";

/** /agent/r/<token>: the shared dashboard and draft review links (F7, F23), read-only. Phase B moves it to /r/<token> (public). */
export default function Page() { return <Suspense><SharePage /></Suspense>; }
