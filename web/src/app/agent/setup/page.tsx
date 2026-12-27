"use client";
import { Suspense } from "react";
import { SetupPage } from "@/components/agent-frame/setup";

/** /agent/setup: first-run setup with the Chief of staff (F1), every state from ?state=. Demo only; the working setup is /agent/start. */
export default function Page() { return <Suspense><SetupPage /></Suspense>; }
